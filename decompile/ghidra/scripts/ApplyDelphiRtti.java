// Apply the Delphi RTTI recovered by tools/delphi_rtti.py to the analysed program:
// label every VMT, create the methods the disassembler missed because nothing
// calls them directly, name methods after the class that declares them (or
// after their published name where one exists), then analyse the new functions.
//
//   postScript ApplyDelphiRtti.java <delphi_classes.csv> <delphi_vtable_methods.csv>
//
//@category MonkeyStory
import ghidra.app.plugin.core.analysis.AutoAnalysisManager;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.SourceType;

import java.io.BufferedReader;
import java.io.FileReader;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;

public class ApplyDelphiRtti extends GhidraScript {

    static List<String> splitCsv(String line) {
        List<String> out = new ArrayList<String>();
        StringBuilder cur = new StringBuilder();
        boolean quoted = false;
        for (int i = 0; i < line.length(); i++) {
            char c = line.charAt(i);
            if (quoted) {
                if (c == '"') {
                    if (i + 1 < line.length() && line.charAt(i + 1) == '"') {
                        cur.append('"');
                        i++;
                    } else {
                        quoted = false;
                    }
                } else {
                    cur.append(c);
                }
            } else if (c == '"') {
                quoted = true;
            } else if (c == ',') {
                out.add(cur.toString());
                cur.setLength(0);
            } else {
                cur.append(c);
            }
        }
        out.add(cur.toString());
        return out;
    }

    static List<List<String>> readCsv(String path) throws Exception {
        List<List<String>> rows = new ArrayList<List<String>>();
        BufferedReader r = new BufferedReader(new FileReader(path));
        String line;
        boolean first = true;
        while ((line = r.readLine()) != null) {
            if (first) {
                first = false;
                continue;
            }
            if (line.trim().isEmpty()) {
                continue;
            }
            rows.add(splitCsv(line));
        }
        r.close();
        return rows;
    }

    static long hex(String s) {
        if (s == null || s.isEmpty()) {
            return 0;
        }
        s = s.trim();
        if (s.startsWith("0x") || s.startsWith("0X")) {
            s = s.substring(2);
        }
        return Long.parseLong(s, 16);
    }

    @Override
    public void run() throws Exception {
        String[] a = getScriptArgs();
        if (a.length < 2) {
            println("usage: ApplyDelphiRtti.java <delphi_classes.csv> <delphi_vtable_methods.csv>");
            return;
        }

        Map<Long, String> nameByVmt = new HashMap<Long, String>();
        Map<Long, Long> parentByVmt = new HashMap<Long, Long>();
        for (List<String> row : readCsv(a[0])) {
            long vmt = hex(row.get(0));
            String name = row.get(1);
            if (name.isEmpty()) {
                continue;
            }
            nameByVmt.put(Long.valueOf(vmt), name);
            String p = row.get(2);
            if (!p.isEmpty() && p.startsWith("0x")) {
                parentByVmt.put(Long.valueOf(vmt), Long.valueOf(hex(p)));
            }
        }
        println("classes: " + nameByVmt.size());

        int labelled = 0;
        for (Map.Entry<Long, String> e : nameByVmt.entrySet()) {
            try {
                createLabel(toAddr(e.getKey().longValue()), "vmt_" + e.getValue(), true, SourceType.USER_DEFINED);
                labelled++;
            } catch (Throwable t) {
                // an existing label at that address is fine
            }
        }
        println("vmt labels: " + labelled);

        // vmt -> slot -> method address
        Map<Long, Map<Integer, Long>> slotOf = new LinkedHashMap<Long, Map<Integer, Long>>();
        Map<Long, String> published = new HashMap<Long, String>();
        TreeSet<Long> methodAddrs = new TreeSet<Long>();
        for (List<String> row : readCsv(a[1])) {
            long vmt = hex(row.get(0));
            int slot = Integer.parseInt(row.get(2));
            long addr = hex(row.get(3));
            String pub = row.size() > 5 ? row.get(5) : "";
            Map<Integer, Long> m = slotOf.get(Long.valueOf(vmt));
            if (m == null) {
                m = new HashMap<Integer, Long>();
                slotOf.put(Long.valueOf(vmt), m);
            }
            m.put(Integer.valueOf(slot), Long.valueOf(addr));
            methodAddrs.add(Long.valueOf(addr));
            if (!pub.isEmpty() && !published.containsKey(Long.valueOf(addr))) {
                published.put(Long.valueOf(addr), pub);
            }
        }
        println("vtable method entries: " + methodAddrs.size());

        // The declaring class for a method is the topmost class whose slot holds
        // that same address; everything below it is an override.
        Map<Long, String> chosen = new HashMap<Long, String>();
        for (Map.Entry<Long, Map<Integer, Long>> e : slotOf.entrySet()) {
            long vmt = e.getKey().longValue();
            for (Map.Entry<Integer, Long> s : e.getValue().entrySet()) {
                int slot = s.getKey().intValue();
                long addr = s.getValue().longValue();
                long declaring = vmt;
                for (int guard = 0; guard < 64; guard++) {
                    Long parent = parentByVmt.get(Long.valueOf(declaring));
                    if (parent == null || parent.longValue() == 0) {
                        break;
                    }
                    Map<Integer, Long> ps = slotOf.get(parent);
                    Long paddr = ps == null ? null : ps.get(Integer.valueOf(slot));
                    if (paddr == null || paddr.longValue() != addr) {
                        break;
                    }
                    declaring = parent.longValue();
                }
                String base = nameByVmt.get(Long.valueOf(declaring));
                if (base == null) {
                    base = nameByVmt.get(Long.valueOf(vmt));
                }
                String name = published.get(Long.valueOf(addr));
                if (name == null || name.isEmpty()) {
                    name = (base == null ? "unknown" : base) + "__vmt" + slot;
                }
                String prev = chosen.get(Long.valueOf(addr));
                if (prev == null || prev.indexOf("__vmt") >= 0) {
                    chosen.put(Long.valueOf(addr), name);
                }
            }
        }

        AddressSet created = new AddressSet();
        int made = 0, renamed = 0, existing = 0, failed = 0;
        for (long addr : methodAddrs) {
            Address at = toAddr(addr);
            String name = chosen.get(Long.valueOf(addr));
            if (name == null) {
                name = "delphi_method_" + Long.toHexString(addr);
            }
            Function f = getFunctionAt(at);
            if (f != null) {
                existing++;
                if (f.getName().startsWith("FUN_") || f.getName().startsWith("thunk_")) {
                    try {
                        f.setName(name, SourceType.USER_DEFINED);
                        renamed++;
                    } catch (Throwable t) {
                        // keep the old name
                    }
                }
                continue;
            }
            Function cf = getFunctionContaining(at);
            if (cf != null && !cf.getEntryPoint().equals(at)) {
                existing++;
                continue;
            }
            try {
                Function nf = createFunction(at, name);
                if (nf == null) {
                    failed++;
                } else {
                    made++;
                    created.addRange(at, at);
                }
            } catch (Throwable t) {
                failed++;
            }
        }
        println("methods: " + made + " created, " + renamed + " renamed, " + existing
                + " already present, " + failed + " refused");

        if (!created.isEmpty()) {
            try {
                analyzeChanges(currentProgram);
                println("analysis completed over the new functions");
            } catch (Throwable t) {
                println("analyzeChanges failed: " + t);
                try {
                    AutoAnalysisManager mgr = AutoAnalysisManager.getAnalysisManager(currentProgram);
                    mgr.startAnalysis(monitor);
                    println("whole-program analysis completed");
                } catch (Throwable t2) {
                    println("analysis over new functions failed: " + t2);
                }
            }
        }
        println("ApplyDelphiRtti done");
    }
}
