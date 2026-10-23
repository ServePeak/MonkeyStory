// Clean up after SweepUndefined: a function created from a prologue guess that
// does not disassemble is not a function, it is data that happens to contain
// those bytes. Try to decode each swept function; remove the ones that yield no
// instruction at all, keep the ones that do.
//
//   postScript CleanSwept.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class CleanSwept extends GhidraScript {

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();
        PrintWriter log = new PrintWriter(new FileWriter(new File(out, "sweep-clean.txt")));

        List<Function> swept = new ArrayList<Function>();
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            if (f.getName().startsWith("swept_")) {
                swept.add(f);
            }
        }
        log.println("swept functions to check: " + swept.size());

        int kept = 0, removed = 0;
        for (Function f : swept) {
            Address at = f.getEntryPoint();
            if (getInstructionAt(at) == null) {
                disassemble(at);
            }
            if (getInstructionAt(at) == null) {
                try {
                    removeFunction(f);
                    removed++;
                } catch (Throwable t) {
                    log.println("  could not remove " + at + " " + t);
                }
            } else {
                kept++;
                long n = f.getBody() == null ? 0 : f.getBody().getNumAddresses();
                log.println("  kept " + at + " " + f.getName() + " " + n + " bytes");
            }
        }
        log.println("kept " + kept + ", removed " + removed);

        // Any other function with no decodable instruction at its entry.
        int empty = 0;
        FunctionIterator fit2 = currentProgram.getFunctionManager().getFunctions(true);
        while (fit2.hasNext()) {
            Function f = fit2.next();
            if (f.isThunk() || f.isExternal()) {
                continue;
            }
            if (getInstructionAt(f.getEntryPoint()) == null) {
                empty++;
                if (empty <= 20) {
                    log.println("  empty body: " + f.getEntryPoint() + " " + f.getName());
                }
            }
        }
        log.println("functions with no instruction at entry: " + empty);

        try {
            analyzeChanges(currentProgram);
            log.println("analysis completed");
        } catch (Throwable t) {
            log.println("analysis failed: " + t);
        }
        log.close();
        println("clean sweep written to " + out + "/sweep-clean.txt");
    }
}
