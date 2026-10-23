// Remove SweepUndefined's prologue guesses (a byte pattern inside data is not
// evidence of a function) and record the quality of everything else, so the
// port knows which entries are solid and which are leads.
//
//   postScript FixSwept.java <out-dir>
//
// Output: out/function-quality.csv with, per function, its body size, whether
// its decoded body ends at a terminator, and whether its name came from a
// class vtable slot rather than from code.
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;

public class FixSwept extends GhidraScript {

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();
        PrintWriter log = new PrintWriter(new FileWriter(new File(out, "fix-swept.txt")));

        int removed = 0;
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            if (f.getName().startsWith("swept_p_")) {
                try {
                    removeFunction(f);
                    removed++;
                } catch (Throwable t) {
                    log.println("could not remove " + f.getEntryPoint() + " " + t);
                }
            }
        }
        log.println("prologue guesses removed: " + removed);

        PrintWriter q = new PrintWriter(new FileWriter(new File(out, "function-quality.csv")));
        q.println("address,name,body_bytes,instructions,ends_terminal,vtable_named");
        int total = 0, terminal = 0, fromVtable = 0, tiny = 0;
        FunctionIterator fit2 = currentProgram.getFunctionManager().getFunctions(true);
        while (fit2.hasNext()) {
            Function f = fit2.next();
            if (f.isThunk() || f.isExternal() || f.getBody() == null) {
                continue;
            }
            total++;
            long bytes = f.getBody().getNumAddresses();
            int insCount = 0;
            boolean ends = false;
            InstructionIterator iit = currentProgram.getListing().getInstructions(f.getBody(), true);
            while (iit.hasNext()) {
                Instruction ins = iit.next();
                insCount++;
                ends = ins.getFlowType().isTerminal() || !ins.getFlowType().isFallthrough();
            }
            if (ends) {
                terminal++;
            }
            if (bytes < 5) {
                tiny++;
            }
            boolean vtable = f.getName().matches(".*__vmt[0-9]+");
            if (vtable) {
                fromVtable++;
            }
            q.println(String.format("%s,%s,%d,%d,%b,%b", f.getEntryPoint(), f.getName(), bytes, insCount, ends, vtable));
        }
        q.close();
        log.println("functions: " + total + ", ending at a terminator: " + terminal
                + ", named from a vtable slot: " + fromVtable + ", under 5 bytes: " + tiny);
        try {
            analyzeChanges(currentProgram);
            log.println("analysis completed");
        } catch (Throwable t) {
            log.println("analysis failed: " + t);
        }
        log.close();
        println("fix-swept written to " + out + "/fix-swept.txt");
    }
}
