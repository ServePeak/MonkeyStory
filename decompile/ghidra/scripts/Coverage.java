// Report how much of each memory block is covered by instructions, defined data,
// or nothing at all, and write out the undefined runs so they can be swept for
// code the analyser never found. Also samples the implausibly small functions.
//
//   postScript Coverage.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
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

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;

public class Coverage extends GhidraScript {

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();
        PrintWriter rep = new PrintWriter(new FileWriter(new File(out, "coverage.txt")));
        PrintWriter runs = new PrintWriter(new FileWriter(new File(out, "undefined_ranges.csv")));
        runs.println("block,start,end,length");

        rep.println("block            total    instructions      data   undefined   undef%");
        long totalUndef = 0;
        for (MemoryBlock b : currentProgram.getMemory().getBlocks()) {
            AddressSetView set = new AddressSet(b.getStart(), b.getEnd());
            AddressSet insSet = new AddressSet();
            AddressSet datSet = new AddressSet();
            InstructionIterator iit = currentProgram.getListing().getInstructions(set, true);
            while (iit.hasNext()) {
                Instruction i = iit.next();
                insSet.addRange(i.getAddress(), i.getMaxAddress());
            }
            DataIterator dit = currentProgram.getListing().getDefinedData(set, true);
            while (dit.hasNext()) {
                Data d = dit.next();
                datSet.addRange(d.getAddress(), d.getMaxAddress());
            }
            AddressSet covered = new AddressSet();
            covered.add(insSet);
            covered.add(datSet);
            long total = set.getNumAddresses();
            long ins = insSet.getNumAddresses();
            long dat = datSet.getNumAddresses();
            long und = total - covered.getNumAddresses();
            rep.println(String.format("%-14s %8d %13d %9d %11d %7.1f%%", b.getName(), total, ins, dat, und,
                    100.0 * und / Math.max(1, total)));
            if (b.isExecute()) {
                totalUndef += und;
                AddressSet undSet = new AddressSet(set);
                undSet.delete(covered);
                AddressRangeIterator rit = undSet.getAddressRanges();
                while (rit.hasNext()) {
                    AddressRange r = rit.next();
                    if (r.getLength() >= 6) {
                        runs.println(String.format("%s,0x%08x,0x%08x,%d", b.getName(),
                                r.getMinAddress().getOffset(), r.getMaxAddress().getOffset(), r.getLength()));
                    }
                }
            }
        }
        rep.println();
        rep.println("undefined bytes inside executable blocks: " + totalUndef);

        rep.println();
        rep.println("functions with a body under 10 bytes:");
        int tiny = 0;
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            if (f.isThunk() || f.isExternal() || f.getBody() == null) {
                continue;
            }
            long n = f.getBody().getNumAddresses();
            if (n < 10) {
                tiny++;
                if (tiny <= 40) {
                    byte[] bs = new byte[(int) n];
                    try {
                        currentProgram.getMemory().getBytes(f.getEntryPoint(), bs);
                    } catch (Throwable t) {
                        // leave zeroes
                    }
                    StringBuilder hex = new StringBuilder();
                    for (int i = 0; i < bs.length; i++) {
                        hex.append(String.format("%02x", bs[i] & 0xff));
                    }
                    rep.println(String.format("  %s %-24s %2d bytes  %s", f.getEntryPoint(), f.getName(), n, hex));
                }
            }
        }
        rep.println("  total under 10 bytes: " + tiny);
        rep.close();
        runs.close();
        println("coverage written to " + out + "/coverage.txt");
    }
}
