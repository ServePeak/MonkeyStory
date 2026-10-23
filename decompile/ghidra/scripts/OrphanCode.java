// Find and claim the code that exists but belongs to no function.
//
// Coverage counts instructions and the flow audit counts references, so a third
// state fell between them: addresses that are disassembled but sit outside every
// function's body. The instance variable accessors at 0x00523xxx are exactly
// that - real, complete, one-line getters and setters that nothing calls
// directly, reached only through the variable table GameMaker builds at init.
// They are in the listing but not in functions.csv, so the decompilation never
// showed them.
//
// This pass reports that code and claims it, using the two signals that
// distinguish a genuine entry from a gap inside an analysed function:
//
//   * the run's start is referenced from defined data (a table owns it), or
//   * the run's start is also the target of a control-flow reference.
//
// It also claims the entry points of the tables we already know: the instance
// accessors in out/instance-fields.csv, the builtin handlers in
// out/builtins.csv, and the vtable methods in out/delphi_vtable_methods.csv.
//
//   postScript OrphanCode.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceIterator;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

public class OrphanCode extends GhidraScript {

    private boolean referencedFromData(Address at) {
        ReferenceIterator it = currentProgram.getReferenceManager().getReferencesTo(at);
        while (it.hasNext()) {
            Reference r = it.next();
            Address from = r.getFromAddress();
            if (from == null) {
                continue;
            }
            if (currentProgram.getListing().getInstructionAt(from) == null) {
                return true;   // the reference comes from data, not from code
            }
        }
        return false;
    }

    private boolean referencedFromCode(Address at) {
        ReferenceIterator it = currentProgram.getReferenceManager().getReferencesTo(at);
        while (it.hasNext()) {
            Reference r = it.next();
            Address from = r.getFromAddress();
            if (from == null) {
                continue;
            }
            if (currentProgram.getListing().getInstructionAt(from) != null) {
                return true;
            }
        }
        return false;
    }

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();
        PrintWriter log = new PrintWriter(new FileWriter(new File(out, "orphan-code.txt")));

        // Contiguous runs of instructions that belong to no function.
        List<Address> runStarts = new ArrayList<Address>();
        long orphanBytes = 0;
        Address runStart = null;
        Address end = null;
        InstructionIterator it = currentProgram.getListing().getInstructions(true);
        while (it.hasNext()) {
            Instruction ins = it.next();
            boolean orphan = currentProgram.getFunctionManager()
                    .getFunctionContaining(ins.getAddress()) == null;
            if (orphan) {
                orphanBytes += ins.getLength();
                if (runStart == null) {
                    runStart = ins.getAddress();
                } else if (end != null && !end.equals(ins.getAddress())) {
                    runStarts.add(runStart);
                    runStart = ins.getAddress();
                }
                end = ins.getAddress().add(ins.getLength());
            } else if (runStart != null) {
                runStarts.add(runStart);
                runStart = null;
                end = null;
            }
        }
        if (runStart != null) {
            runStarts.add(runStart);
        }
        log.println("orphan instructions: " + orphanBytes + " bytes in " + runStarts.size() + " runs");
        println("orphan instructions: " + orphanBytes + " bytes in " + runStarts.size() + " runs");

        // Table entry points we already know about.
        Set<Address> wanted = new HashSet<Address>();
        addFromCsv(new File(out, "instance-fields.csv"), wanted, 1, 2);
        addFromCsv(new File(out, "builtins.csv"), wanted, 2, -1);
        addFromCsv(new File(out, "delphi_vtable_methods.csv"), wanted, 3, -1);
        log.println("known table entry points: " + wanted.size());

        int claimedTable = 0, claimedOrphan = 0, refused = 0;
        for (Address at : wanted) {
            if (getFunctionAt(at) != null) {
                continue;
            }
            if (getFunctionContaining(at) != null) {
                continue;
            }
            if (claim(at, "table_" + at.toString())) {
                claimedTable++;
            } else {
                refused++;
            }
        }
        for (Address at : runStarts) {
            if (getFunctionAt(at) != null) {
                continue;
            }
            if (referencedFromData(at) || referencedFromCode(at)) {
                if (claim(at, "orphan_" + at.toString())) {
                    claimedOrphan++;
                }
            }
        }
        log.println("claimed from known tables: " + claimedTable);
        log.println("claimed from orphan runs: " + claimedOrphan);
        log.println("refused: " + refused);
        log.close();

        try {
            analyzeChanges(currentProgram);
            println("analysis completed over the claimed entries");
        } catch (Throwable t) {
            println("analysis failed: " + t);
        }
        println("claimed " + claimedTable + " table entries and " + claimedOrphan + " orphan runs");
    }

    private boolean claim(Address at, String name) {
        try {
            disassemble(at);
            Function f = createFunction(at, name);
            return f != null;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Read one hex address column (and optionally a second) from a CSV. */
    private void addFromCsv(File csv, Set<Address> into, int column, int column2) throws Exception {
        if (!csv.exists()) {
            return;
        }
        BufferedReader r = new BufferedReader(new FileReader(csv));
        String line;
        boolean first = true;
        while ((line = r.readLine()) != null) {
            if (first) {
                first = false;
                continue;
            }
            String[] parts = line.split(",");
            for (int col : new int[] { column, column2 }) {
                if (col < 0 || col >= parts.length) {
                    continue;
                }
                String text = parts[col].trim().replace("&", "").replace("LAB_", "").replace("FUN_", "");
                if (!text.matches("(0x)?[0-9a-fA-F]{6,8}")) {
                    continue;
                }
                try {
                    into.add(toAddr(text.startsWith("0x") ? text : "0x" + text));
                } catch (Throwable t) {
                    // ignore malformed cells
                }
            }
        }
        r.close();
    }
}
