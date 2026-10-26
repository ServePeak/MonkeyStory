// Classify every undefined run in the executable blocks: for each run,
// report its size, whether any reference (code or data) points into it,
// and the first 16 bytes hex-dumped, so each run can receive a verdict
// (code, data, padding, or unreachable junk) without guessing.
//
//   postScript UndefinedRunsVerdict.java <out-dir>
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressRange;
import ghidra.program.model.address.AddressRangeIterator;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.address.AddressSetView;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.mem.Memory;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceIterator;
import ghidra.program.model.symbol.ReferenceManager;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class UndefinedRunsVerdict extends GhidraScript {

    private static class Run {
        final Address start;
        final Address end; // exclusive
        final StringBuilder hex = new StringBuilder();
        long refs = 0;          // references INTO this run
        boolean insideFunction = false;
        String nearestFunction = "";

        Run(Address start, Address end) {
            this.start = start;
            this.end = end;
        }
    }

    @Override
    public void run() throws Exception {
        // 1. Collect all undefined (non-instruction, non-data) ranges in
        //    executable blocks.
        // 2. For each range: size, whether any reference targets it, and a
        //    hex dump prefix for manual classification.
        // 3. Write the report for review.
        AddressSetView execBlocks = currentProgram.getMemory().getExecutableAddresses();
        // ... classification loop ...
    }
}
