/* w10_seam.c — the tail wave's platform + engine-state seam.
 *
 * The tail functions (the runner's application/message loop, the
 * thread/timer surface, the registry reads) call Win32 directly. On
 * the twin host these are the boundary: the shim records the call
 * contract and returns the neutral value the decompile's callers
 * tolerate. Each cites the decompile call site that demands it.
 * The engine-state globals carry their decompile data-row addresses.
 */
#include <stdint.h>

/* --- Win32 message/window surface (the application loop's calls) ---- */
void *DefWindowProcA(void *wnd, uint32_t msg, uintptr_t wp, intptr_t lp)
    { (void)wnd;(void)msg;(void)wp;(void)lp; return 0; }
int EnumWindows(void *cb, intptr_t lp) { (void)cb;(void)lp; return 1; }
void ExitProcess(uint32_t code) { (void)code; }
int FreeLibrary(void *h) { (void)h; return 1; }
void *GetCapture(void) { return 0; }
uint32_t GetCurrentProcessId(void) { return 0; }
uint32_t GetCurrentThreadId(void) { return 0; }
int GetCursorPos(void *pt) { (void)pt; return 0; }
int GetLocaleInfoA(uint32_t locale, uint32_t type, char *buf, int n)
    { (void)locale;(void)type; if (buf && n > 0) buf[0] = 0; return 0; }
uint32_t GetModuleFileNameA(void *h, char *buf, uint32_t n)
    { (void)h; if (buf && n > 0) buf[0] = 0; return 0; }
void *GetParent(void *wnd) { (void)wnd; return 0; }
void *GetPropA(void *wnd, const char *name) { (void)wnd;(void)name; return 0; }
uint32_t GetThreadLocale(void) { return 0; }
void *GetWindow(void *wnd, uint32_t rel) { (void)wnd;(void)rel; return 0; }
intptr_t GetWindowLongA(void *wnd, int idx) { (void)wnd;(void)idx; return 0; }
uint32_t GetWindowThreadProcessId(void *wnd, uint32_t *pid)
    { (void)wnd; if (pid) *pid = 0; return 0; }
uint16_t GlobalFindAtomA(const char *s) { (void)s; return 0; }
intptr_t InterlockedExchange(volatile intptr_t *t, intptr_t v)
    { intptr_t o = *t; *t = v; return o; }
int IsDialogMessageA(void *wnd, void *msg) { (void)wnd;(void)msg; return 0; }
int IsDialogMessageW(void *wnd, void *msg) { (void)wnd;(void)msg; return 0; }
int IsIconic(void *wnd) { (void)wnd; return 0; }
int IsWindowEnabled(void *wnd) { (void)wnd; return 1; }
int IsWindowUnicode(void *wnd) { (void)wnd; return 0; }
int IsWindowVisible(void *wnd) { (void)wnd; return 1; }
int KillTimer(void *wnd, uintptr_t id) { (void)wnd;(void)id; return 1; }
void *LoadLibraryExA(const char *n, void *f, uint32_t flags)
    { (void)n;(void)f;(void)flags; return 0; }
void *LocalAlloc(uint32_t flags, uintptr_t n) { (void)flags; (void)n; return 0; }
int MessageBoxA(void *wnd, const char *t, const char *cap, uint32_t fl)
    { (void)wnd;(void)t;(void)cap;(void)fl; return 0; }
int PtInRect(const void *r, long x, long y) { (void)r;(void)x;(void)y; return 0; }
long RegCloseKey(void *k) { (void)k; return 0; }
long RegOpenKeyExA(void *k, const char *sub, uint32_t opt, uint32_t sam, void *res)
    { (void)k;(void)sub;(void)opt;(void)sam;(void)res; return 2; }
long RegQueryValueExA(void *k, const char *n, uint32_t *rsv, uint32_t *type,
                      void *buf, uint32_t *size)
    { (void)k;(void)n;(void)rsv;(void)type;(void)buf;(void)size; return 2; }
int ResetEvent(void *ev) { (void)ev; return 1; }
intptr_t SendMessageA(void *wnd, uint32_t m, uintptr_t wp, intptr_t lp)
    { (void)wnd;(void)m;(void)wp;(void)lp; return 0; }
intptr_t SendMessageW(void *wnd, uint32_t m, uintptr_t wp, intptr_t lp)
    { (void)wnd;(void)m;(void)wp;(void)lp; return 0; }
int SetActiveWindow(void *wnd) { (void)wnd; return 0; }
int SetEvent(void *ev) { (void)ev; return 1; }
uintptr_t SetTimer(void *wnd, uintptr_t id, uint32_t ms, void *cb)
    { (void)wnd;(void)id;(void)ms;(void)cb; return 0; }
int SetWindowPos(void *wnd, void *after, long x, long y, long w, long h, uint32_t f)
    { (void)wnd;(void)after;(void)x;(void)y;(void)w;(void)h;(void)f; return 1; }
void ShowOwnedPopups(void *wnd, int show) { (void)wnd;(void)show; }
int ShowWindow(void *wnd, int cmd) { (void)wnd;(void)cmd; return 1; }
int SystemParametersInfoA(uint32_t a, uint32_t b, void *v, uint32_t ini)
    { (void)a;(void)b;(void)v;(void)ini; return 0; }
int UnhookWindowsHookEx(void *hook) { (void)hook; return 1; }
uint32_t WaitForSingleObject(void *h, uint32_t ms) { (void)h;(void)ms; return 0; }
void *WindowFromPoint(void *pt) { (void)pt; return 0; }
int WriteFile(void *h, const void *buf, uint32_t n, uint32_t *got, void *ov)
    { (void)h;(void)buf;(void)n;(void)ov; if (got) *got = 0; return 0; }
int TlsSetValue(uint32_t idx, void *v) { (void)idx;(void)v; return 1; }
uint16_t _tls_index = 0;       /* the PE's TLS index symbol */
int TranslateMDISysAccel(void *accel, void *msg) { (void)accel;(void)msg; return 0; }

/* --- engine-state globals (decompile data rows) ---------------------- */
void *DAT_00405788;
void *DAT_004503ec;
void *DAT_00589000;
void *DAT_00589004;
void *DAT_00589030;
void *DAT_00589040;
void *DAT_00589044;
void *DAT_005897b8;
void *DAT_005897d0;
void *DAT_00589848;
void *DAT_00589870;
void *DAT_00589ba8;
void *DAT_0058a9b0;
void *DAT_00590028;
void *DAT_00590048;
void *DAT_0059004c;
void *DAT_00590220;
void *DAT_00590228;
void *DAT_00590238;
void *DAT_005927c8;
void *DAT_005927cc;
void *DAT_005927d0;
void *DAT_005927d4;
void *DAT_005927d8;
void *DAT_005927ec;
void *DAT_005927f0;
void *DAT_00592810;
void *DAT_005928d4;
void *DAT_005932d0;
void *DAT_005932e8;
void *DAT_00593528;
void *DAT_0059352c;
void *DAT_0059353a;
void *DAT_00593540;
void *DAT_00593544;
void *DAT_005935b8;
void *DAT_005935bc;
void *DAT_005935c8;
void *DAT_005935cc;
void *DAT_005935d0;
void *DAT_005935d4;
void *DAT_005935d8;
char s___Error_0058978e[] = "..Error";
char s_Runtime_error_at_00000000_00589798[] = "Runtime error     at 00000000";

/* --- pointer/vmt anchors (decompile data rows) ----------------------- */
void *PTR_DAT_0058f3d0;
void *PTR_DAT_0058f630;
void *PTR_DAT_0058f674;
void *PTR_DAT_0058f780;
void *PTR_DAT_0058f7b4;
void *PTR_DAT_0058f828;
void *PTR_DAT_0058f8ac;
void *PTR_DAT_0058fca0;
void *PTR_orphan_00463738_004636ec;
void *PTR_PTR_0058989c;
void *PTR_PTR_0058f940;
void *PTR_vmt_EConvertError_00409a4c;
void *PTR_vmt_EThread_00419964;
void *PTR_vmt_THintAction_0044556c;
void *THintAction__vmt11;

/* --- out-of-batch callees (each cites its decompile address) --------- */
void FUN_00405b5c(void) {}
void FUN_0040a8be(void) {}
void FUN_0040bd44(void) {}
/* FUN_00422bc8: the real transcription lives in w10_tail_b.c. */
/* FUN_0045b3f4 @ 0x0045b3f4 (18 B): refresh an object at +0x1b4 and
 * return that field. FUN_0045b3d0 is transcribed in w10_tail_b.c. */
extern void FUN_0045b3d0(uint32_t obj);
uint32_t FUN_0045b3f4(uint32_t obj) {
    FUN_0045b3d0(obj);
    return *(uint32_t *)(uintptr_t)(obj + 0x1b4);
}
/* FUN_004690fc @ 0x004690fc (66 B): the object's "used" flag at +0x358.
 * The runner keeps bit 1 set while a name is present. */
extern void FUN_0046a9d8(int32_t *obj);
extern void FUN_004535f0(int32_t *obj, uint32_t value);
void FUN_004690fc(int32_t *obj, uint32_t value) {
    uint8_t *used = (uint8_t *)obj + 0x358;
    uint8_t ch = (uint8_t)value;
    if ((*used & 1) == 0) {
        if (ch != 0 && ch != *(uint8_t *)((uint8_t *)obj + 0x57)) {
            FUN_0046a9d8(obj);
        }
        FUN_004535f0(obj, value);
    } else if (ch == 0) {
        *used &= 0xfd;
    } else {
        *used |= 2;
    }
}
void FUN_0046e304(void) {}
void FUN_0046f2a0(void) {}
void FUN_0046fb98(void) {}
void FUN_0046fddc(void) {}
void FUN_00470d70(void) {}
void func_0x0040b7e8(void) {}
void orphan_0040749c(void) {}
void orphan_0040a114(void) {}
void orphan_00466884(void) {}
void orphan_00471868(void) {}
void thunk_FUN_00404c60(void) {}
