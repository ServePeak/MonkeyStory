// Refill the bodies of the functions split out by AddMissedEntries.
//
// That pass cleared a 32-byte window at each target so a function could be
// created there, which left the window's bytes undefined instead of re-decoded.
// Coverage is the whole point of this workspace, so rebuild each split function
// properly: remove it, disassemble its entry, then create it again so its body is
// the decoded run rather than a gap.
//
//   postScript RefillSplits.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class RefillSplits extends GhidraScript {

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();
        PrintWriter log = new PrintWriter(new FileWriter(new File(out, "refill-splits.txt")));

        List<Address> splits = new ArrayList<Address>();
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            if (f.getName().startsWith("split_")) {
                splits.add(f.getEntryPoint());
            }
        }
        log.println("split functions to rebuild: " + splits.size());

        int rebuilt = 0;
        for (Address at : splits) {
            Function f = getFunctionAt(at);
            String name = f == null ? "split_" + at : f.getName();
            if (f != null) {
                try {
                    removeFunction(f);
                } catch (Throwable t) {
                    log.println("could not remove " + at + ": " + t);
                    continue;
                }
            }
            try {
                // One instruction at the entry, then createFunction and the
                // analysis fill the body from there.
                disassemble(at);
                Function nf = createFunction(at, name);
                if (nf == null) {
                    log.println("could not recreate " + at);
                } else {
                    rebuilt++;
                    long body = nf.getBody() == null ? 0 : nf.getBody().getNumAddresses();
                    log.println(String.format("rebuilt %s %-22s %d bytes", at, name, body));
                }
            } catch (Throwable t) {
                log.println("error on " + at + ": " + t);
            }
        }
        log.println("rebuilt " + rebuilt);
        log.close();

        try {
            analyzeChanges(currentProgram);
            log.flush();
            println("analysis completed over the rebuilt entries");
        } catch (Throwable t) {
            println("analysis failed: " + t);
        }
        println("rebuilt " + rebuilt + " split functions");
    }
}
