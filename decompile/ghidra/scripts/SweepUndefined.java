// Sweep the undefined runs inside executable blocks for code the analyser never
// decoded, using the two signals that can justify decoding something:
//
//   * an existing instruction transfers control into the run (a call or jump
//     target is proof of code);
//   * the run contains a compiler prologue byte pattern, which is how an
//     otherwise unreferenced function (only ever reached through a vtable or a
//     jump table) gets found.
//
// Anything else in the runs is left alone: guessing produces junk functions and
// junk functions are worse than a documented gap. Functions whose entry is an
// epilogue fragment are removed, because those are the analyser having split a
// function that was already understood.
//
//   postScript SweepUndefined.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressRange;
import ghidra.program.model.address.AddressRangeIterator;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.address.AddressSetView;
import ghidra.program.model.listing.Data;
import ghidra.program.model.listing.DataIterator;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceIterator;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;

public class SweepUndefined extends GhidraScript {

    private static final byte[][] PROLOGUES = {
        { (byte) 0x55, (byte) 0x8b, (byte) 0xec },                       // push ebp; mov ebp, esp
        { (byte) 0x8b, (byte) 0xff, (byte) 0x55, (byte) 0x8b, (byte) 0xec }, // mov edi, edi; push ebp; mov ebp, esp
        { (byte) 0x55, (byte) 0x8b, (byte) 0x6c, (byte) 0x24 },          // push ebp; mov ebp, [esp+n]
        { (byte) 0x53, (byte) 0x56, (byte) 0x57, (byte) 0x55, (byte) 0x8b, (byte) 0xec }, // push ebx/esi/edi; push ebp; mov ebp, esp
    };

    private static final byte[][] EPILOGUES = {
        { (byte) 0x8b, (byte) 0xe5, (byte) 0x5d, (byte) 0xc2 },          // mov esp, ebp; pop ebp; ret n
        { (byte) 0x8b, (byte) 0xe5, (byte) 0x5d, (byte) 0xc3 },          // mov esp, ebp; pop ebp; ret
        { (byte) 0x5b, (byte) 0x5e, (byte) 0x5f, (byte) 0x8b, (byte) 0xe5, (byte) 0x5d, (byte) 0xc2 },
        { (byte) 0x5b, (byte) 0x5e, (byte) 0x5f, (byte) 0x8b, (byte) 0xe5, (byte) 0x5d, (byte) 0xc3 },
    };

    private boolean startsWith(Address at, byte[][] patterns) {
        byte[] buf = new byte[8];
        int n;
        try {
            n = currentProgram.getMemory().getBytes(at, buf);
        } catch (Throwable t) {
            return false;
        }
        for (byte[] p : patterns) {
            if (n < p.length) {
                continue;
            }
            boolean ok = true;
            for (int i = 0; i < p.length; i++) {
                if (buf[i] != p[i]) {
                    ok = false;
                    break;
                }
            }
            if (ok) {
                return true;
            }
        }
        return false;
    }

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();
        PrintWriter log = new PrintWriter(new FileWriter(new File(out, "sweep.txt")));

        // Undefined runs inside executable blocks.
        TreeMap<Long, AddressRange> runs = new TreeMap<Long, AddressRange>();
        long undefinedBytes = 0;
        for (MemoryBlock b : currentProgram.getMemory().getBlocks()) {
            if (!b.isExecute()) {
                continue;
            }
            AddressSetView set = new AddressSet(b.getStart(), b.getEnd());
            AddressSet covered = new AddressSet();
            InstructionIterator iit = currentProgram.getListing().getInstructions(set, true);
            while (iit.hasNext()) {
                Instruction i = iit.next();
                covered.addRange(i.getAddress(), i.getMaxAddress());
            }
            DataIterator dit = currentProgram.getListing().getDefinedData(set, true);
            while (dit.hasNext()) {
                Data d = dit.next();
                covered.addRange(d.getAddress(), d.getMaxAddress());
            }
            AddressSet und = new AddressSet(set);
            und.delete(covered);
            AddressRangeIterator rit = und.getAddressRanges();
            while (rit.hasNext()) {
                AddressRange r = rit.next();
                runs.put(Long.valueOf(r.getMinAddress().getOffset()), r);
                undefinedBytes += r.getLength();
            }
        }
        log.println("undefined runs: " + runs.size() + " covering " + undefinedBytes + " bytes");

        // Control-flow targets landing inside those runs.
        List<Long> targets = new ArrayList<Long>();
        ReferenceIterator refs = currentProgram.getReferenceManager()
                .getReferenceIterator(currentProgram.getMinAddress());
        int scanned = 0;
        while (refs.hasNext()) {
            Reference r = refs.next();
            scanned++;
            if (!r.getReferenceType().isCall() && !r.getReferenceType().isJump() && !r.getReferenceType().isFlow()) {
                continue;
            }
            long to = r.getToAddress().getOffset();
            Long floor = runs.floorKey(Long.valueOf(to));
            if (floor == null) {
                continue;
            }
            AddressRange range = runs.get(floor);
            if (to <= range.getMaxAddress().getOffset()) {
                targets.add(Long.valueOf(to));
            }
        }
        log.println("references scanned: " + scanned + ", flow targets inside undefined runs: " + targets.size());

        int created = 0, disassembled = 0;
        for (Long t : targets) {
            Address at = toAddr(t.longValue());
            if (getInstructionAt(at) != null) {
                continue;
            }
            boolean isRunStart = runs.get(Long.valueOf(t.longValue())) != null;
            if (isRunStart || startsWith(at, PROLOGUES)) {
                if (getFunctionAt(at) == null && getFunctionContaining(at) == null) {
                    if (createFunction(at, "swept_" + Long.toHexString(t.longValue())) != null) {
                        created++;
                        continue;
                    }
                }
            }
            if (disassemble(at)) {
                disassembled++;
            }
        }
        log.println("functions created from flow targets: " + created + ", addresses disassembled: " + disassembled);

        int fromPrologues = 0;
        for (AddressRange r : runs.values()) {
            long a = r.getMinAddress().getOffset();
            long end = r.getMaxAddress().getOffset();
                for (long p = a; p <= end; p += 1) {
                Address at = toAddr(p);
                if (getInstructionAt(at) != null) {
                    continue;
                }
                if (!startsWith(at, PROLOGUES)) {
                    continue;
                }
                if (getFunctionAt(at) != null || getFunctionContaining(at) != null) {
                    continue;
                }
                if (createFunction(at, "swept_p_" + Long.toHexString(p)) != null) {
                    disassemble(at);
                    fromPrologues++;
                }
            }
        }
        log.println("functions created from prologue patterns: " + fromPrologues);

        // Remove functions whose entry is an epilogue fragment.
        List<Address> toRemove = new ArrayList<Address>();
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            if (f.isThunk() || f.isExternal() || f.getBody() == null) {
                continue;
            }
            if (f.getBody().getNumAddresses() < 16 && startsWith(f.getEntryPoint(), EPILOGUES)) {
                toRemove.add(f.getEntryPoint());
            }
        }
        int removed = 0;
        for (Address a : toRemove) {
            Function f = currentProgram.getFunctionManager().getFunctionAt(a);
            if (f == null) {
                continue;
            }
            try {
                removeFunction(f);
                removed++;
            } catch (Throwable t) {
                // leave it
            }
        }
        log.println("epilogue fragments removed: " + removed + " of " + toRemove.size());

        try {
            analyzeChanges(currentProgram);
            log.println("analysis over the swept addresses completed");
        } catch (Throwable t) {
            log.println("analysis failed: " + t);
        }
        log.close();
        println("sweep written to " + out + "/sweep.txt");
    }
}
