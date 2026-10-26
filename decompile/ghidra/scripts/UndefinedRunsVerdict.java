// Classify every undefined run in the executable blocks. For each run:
// size, reference count into it (code and data separately), whether it
// sits inside a function body, the nearest function, and a 16-byte hex
// prefix. This is the input to the P0.3 verdict pass: every byte of
// .text must end up instruction, defined data, or a *recorded* reason.
//
//   postScript UndefinedRunsVerdict.java <out-dir>
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressIterator;
import ghidra.program.model.address.AddressRange;
import ghidra.program.model.address.AddressRangeIterator;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.address.AddressSetView;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.mem.Memory;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceManager;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class UndefinedRunsVerdict extends GhidraScript {

    private static class Run {
        final Address start;
        final long size;
        long codeRefs;
        long dataRefs;
        boolean inFunction;
        String nearest = "";
        final StringBuilder hex = new StringBuilder();

        Run(Address start, long size) {
            this.start = start;
            this.size = size;
        }
    }

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        File outDir = new File(args.length > 0 ? args[0] : ".");
        Memory mem = currentProgram.getMemory();
        ReferenceManager refs = currentProgram.getReferenceManager();

        // 1. Undefined = executable, not instruction, not defined data.
        AddressSet undefined = new AddressSet();
        for (AddressRange r : mem.getExecuteSet().getAddressRanges()) {
            Address a = r.getMinAddress();
            while (a != null && a.compareTo(r.getMaxAddress()) <= 0) {
                Instruction i = getInstructionAt(a);
                if (i != null) {
                    a = i.getMaxAddress().next();
                } else if (getDataAt(a) != null) {
                    a = getDataAt(a).getMaxAddress().next();
                } else {
                    undefined.add(a);
                    a = a.next();
                }
            }
        }

        // 2. Build the runs and census each one.
        List<Run> runs = new ArrayList<>();
        byte[] buf = new byte[16];
        AddressRangeIterator it = undefined.getAddressRanges();
        while (it.hasNext()) {
            AddressRange r = it.next();
            Run run = new Run(r.getMinAddress(), r.getLength());
            Function f = getFunctionBefore(r.getMinAddress());
            if (f != null) {
                run.nearest = f.getName() + "@" + f.getEntryPoint();
            }
            try {
                mem.getBytes(r.getMinAddress(), buf);
                for (byte b : buf) {
                    run.hex.append(String.format("%02x", b));
                }
            } catch (Exception ignored) {
            }
            // References INTO the run: iterate the defined reference set
            // over this range.
            AddressIterator ri = refs.getReferenceDestinationIterator(r.getMinAddress(), true);
            while (ri.hasNext()) {
                Address dest = ri.next();
                if (dest.compareTo(r.getMaxAddress()) > 0) {
                    break;
                }
                for (Reference ref : refs.getReferencesTo(dest)) {
                    if (ref.getReferenceType().isData()) {
                        run.dataRefs++;
                    } else {
                        run.codeRefs++;
                    }
                }
            }
            runs.add(run);
        }

        // 3. Report.
        File csv = new File(outDir, "undefined_runs.csv");
        try (PrintWriter w = new PrintWriter(new FileWriter(csv))) {
            w.println("start,end,size,code_refs,data_refs,in_function,nearest,hex16");
            for (Run run : runs) {
                w.printf("%s,%s,%d,%d,%d,%b,%s,%s%n",
                        run.start, run.start.add(run.size - 1), run.size,
                        run.codeRefs, run.dataRefs, run.inFunction,
                        run.nearest, run.hex);
            }
        }
        long bytes = 0;
        long referenced = 0;
        for (Run run : runs) {
            bytes += run.size;
            if (run.codeRefs + run.dataRefs > 0) {
                referenced += run.size;
            }
        }
        println("runs: " + runs.size() + ", bytes: " + bytes
                + ", bytes with any reference into them: " + referenced);
        println("undefined_runs.csv written to " + csv.getAbsolutePath());
    }
}
