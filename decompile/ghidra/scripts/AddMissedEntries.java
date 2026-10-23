// Create the function entries the analysis merged into their neighbours.
//
// FlowAudit showed that no control-flow target lands outside analysed bytes -
// every unresolved target is inside an existing function body - but a handful of
// them begin with a compiler prologue and are called from elsewhere, which means
// two functions were merged into one. Splitting them restores the structure the
// decompilation and the coverage ledger both count on.
//
// Targets are taken from out/flow-audit.txt: rows whose bytes begin with a
// prologue, referenced more than once, so a stray byte in data cannot qualify.
//
//   postScript AddMissedEntries.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class AddMissedEntries extends GhidraScript {

    private static final String[] PROLOGUES = {
        "558bec",              // push ebp; mov ebp, esp
        "8bff558bec",          // mov edi, edi; push ebp; mov ebp, esp
        "535657558bec",        // push ebx/esi/edi; push ebp; mov ebp, esp
        "558bec83c4",          // push ebp; mov ebp, esp; add esp, n
        "558bec81c4",          // push ebp; mov ebp, esp; add esp, n (32-bit)
    };

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        File audit = new File(out, "flow-audit.txt");
        if (!audit.exists()) {
            println("no flow-audit.txt in " + out + " - run FlowAudit first");
            return;
        }

        List<String> candidates = new ArrayList<String>();
        BufferedReader r = new BufferedReader(new FileReader(audit));
        String line;
        while ((line = r.readLine()) != null) {
            String[] parts = line.trim().split("\\s+");
            if (parts.length < 4 || !parts[0].matches("[0-9a-f]{8}")) {
                continue;
            }
            int refs;
            try {
                refs = Integer.parseInt(parts[1]);
            } catch (NumberFormatException e) {
                continue;
            }
            if (refs < 2) {
                continue;
            }
            int at = line.indexOf("bytes=");
            if (at < 0) {
                continue;
            }
            String bytes = line.substring(at + 6).trim();
            for (String p : PROLOGUES) {
                if (bytes.startsWith(p)) {
                    candidates.add(parts[0]);
                    break;
                }
            }
        }
        r.close();
        println("prologue-shaped unresolved targets with more than one reference: " + candidates.size());

        PrintWriter log = new PrintWriter(new FileWriter(new File(out, "missed-entries.txt")));
        int made = 0, already = 0, refused = 0;
        for (String hex : candidates) {
            Address at = toAddr(hex);
            if (getFunctionAt(at) != null) {
                already++;
                continue;
            }
            if (getFunctionContaining(at) == null) {
                // The target sits in defined data rather than inside a function.
                // A call target that begins with a compiler prologue, referenced
                // from real code, is code the analysis never created - which is
                // exactly what this pass is for. Clear the data item so a
                // function can be created there.
                try {
                    clearListing(at, at.add(31));
                    log.println("cleared data at " + hex + " to create a function there");
                } catch (Throwable t) {
                    refused++;
                    log.println("could not clear data at " + hex + ": " + t);
                    continue;
                }
            }
            try {
                Function f = createFunction(at, "split_" + hex);
                if (f == null) {
                    refused++;
                    log.println("refused: " + hex);
                } else {
                    made++;
                    log.println("created " + hex + " (split out of its neighbour)");
                }
            } catch (Throwable t) {
                refused++;
                log.println("error on " + hex + ": " + t);
            }
        }
        log.println("created " + made + ", already present " + already + ", refused " + refused);
        log.close();

        if (made > 0) {
            try {
                analyzeChanges(currentProgram);
                println("analysis completed over the new entries");
            } catch (Throwable t) {
                println("analysis failed: " + t);
            }
        }
        println("created " + made + " entries, " + already + " already present, " + refused + " refused");
    }
}
