/*
 * d3d8_hook.c — Wine d3d8.dll forwarder: hooks IDirect3DDevice8::Present,
 * dumps the backbuffer to a BMP per frame, then forwards to the real
 * d3d8.dll.
 *
 * Injection (Wine):
 *   1. Build:  i686-w64-mingw32-gcc -shared -mdll -o d3d8_hook.dll
 *              d3d8_hook.c -Wl,--out-implib,libd3d8_hook.a
 *              -Wl,--kill-at  (stdcall names)
 *   2. Rename: cp ~/.wine/drive_c/windows/syswow64/d3d8.dll \
 *                 ~/.wine/drive_c/windows/syswow64/d3d8_real.dll
 *              cp d3d8_hook.dll ~/.wine/drive_c/windows/syswow64/d3d8.dll
 *   3. Run:    WINEDLLOVERRIDES="d3d8=n" D3D8_HOOK_DIR=/tmp/frames \
 *              wine MonkeyStoryv400.exe
 *
 * Env vars:
 *   D3D8_HOOK_DIR   output directory for frame_NNNNNN.bmp (default ".")
 *   D3D8_HOOK_EVERY dump every Nth frame (default 1 = every frame)
 *   D3D8_HOOK_MAX   stop writing after this many files (default 100000)
 */

#include <windows.h>
#include <d3d8.h>
static const GUID my_IID_IDirect3DTexture8 =
    { 0xe4cdd575, 0x2866, 0x4f01,
      { 0xb1, 0x2e, 0x7e, 0xec, 0xe1, 0xec, 0x93, 0x58 } };
#include <stdio.h>
#include <stdlib.h>

/* ------------------------------------------------------------------ */
/* Real d3d8.dll, loaded once at DLL_PROCESS_ATTACH                    */
/* ------------------------------------------------------------------ */

static HMODULE g_real_d3d8;
typedef IDirect3D8 *(WINAPI *Direct3DCreate8_fn)(UINT SDKVersion);

static IDirect3D8 *(WINAPI *real_Direct3DCreate8)(UINT SDKVersion);
static void        (WINAPI *real_DebugSetMute)(void);
static int          (WINAPI *real_D3D8GetSWInfo)(void);
static HRESULT      (WINAPI *real_ValidatePixelShader)(const DWORD *, const DWORD *, WINBOOL, char *);
static HRESULT      (WINAPI *real_ValidateVertexShader)(const DWORD *, const DWORD *, WINBOOL, char *);

/* ------------------------------------------------------------------ */
/* Config                                                              */
/* ------------------------------------------------------------------ */

static unsigned g_every = 1;     /* dump every Nth frame          */
static unsigned g_max   = 100000;/* stop after this many files    */
static unsigned g_seq;           /* total Present calls seen      */
static int g_drive;              /* in-process input driver (test) */
static DWORD WINAPI drive_thread(LPVOID arg);
static unsigned g_tex_seq;       /* texture dumps written so far  */
static unsigned g_written;       /* files written so far          */
static char     g_dir[MAX_PATH] = ".";

/* ------------------------------------------------------------------ */
/* Backbuffer capture + BMP writer                                     */
/* ------------------------------------------------------------------ */

static void write_bmp(const char *path, int w, int h, const unsigned char *bgra)
{
    FILE *f = fopen(path, "wb");
    if (!f) { fprintf(stderr, "d3d8_hook: cannot open %s\n", path); return; }
    int row = w * 4;
    int pad = (4 - (row % 4)) % 4;
    int data = (row + pad) * h;
    unsigned char header[54] = {0};
    header[0] = 'B'; header[1] = 'M';
    *(int *)(header + 2) = 54 + data;
    *(int *)(header + 10) = 54;
    *(int *)(header + 14) = 40;
    *(int *)(header + 18) = w;
    *(int *)(header + 22) = h;
    *(short *)(header + 26) = 1;
    *(short *)(header + 28) = 32;
    *(int *)(header + 34) = data;
    fwrite(header, 1, 54, f);
    /* BMP rows are bottom-up; backbuffer LockRect gives top-down, so
     * write the rows reversed. */
    for (int y = h - 1; y >= 0; y--)
        fwrite(bgra + y * row, 1, row, f);
    fclose(f);
}

/* Copy the device's backbuffer (surface 0) into a system-memory surface
 * we can LockRect, and write it out as a BMP. */
static void capture_frame(IDirect3DDevice8 *dev)
{
    IDirect3DSurface8 *backbuf = NULL;
    IDirect3DSurface8 *sys = NULL;
    D3DSURFACE_DESC desc;
    D3DLOCKED_RECT lr;
    char path[MAX_PATH];
    HRESULT hr;

    if (FAILED(IDirect3DDevice8_GetBackBuffer(dev, 0, D3DBACKBUFFER_TYPE_MONO,
                                              &backbuf)) || !backbuf)
        return;
    if (FAILED(IDirect3DSurface8_GetDesc(backbuf, &desc)))
        goto out;

    hr = IDirect3DDevice8_CreateImageSurface(dev, desc.Width, desc.Height,
                                             desc.Format, &sys);
    if (FAILED(hr) || !sys)
        goto out;

    RECT whole = { 0, 0, (LONG)desc.Width, (LONG)desc.Height };
    POINT zero = { 0, 0 };
    if (FAILED(IDirect3DDevice8_CopyRects(dev, backbuf, &whole, 1, sys, &zero)))
        goto out;

    if (FAILED(IDirect3DSurface8_LockRect(sys, &lr, NULL, D3DLOCK_READONLY)))
        goto out;

    snprintf(path, sizeof(path), "%s/frame_%06u.bmp", g_dir, g_written + 1);
    write_bmp(path, desc.Width, desc.Height, (const unsigned char *)lr.pBits);
    g_written++;

    IDirect3DSurface8_UnlockRect(sys);

out:
    if (sys)     IDirect3DSurface8_Release(sys);
    if (backbuf) IDirect3DSurface8_Release(backbuf);
}

/* ------------------------------------------------------------------ */
/* Present hook: invoked for every IDirect3DDevice8::Present           */
/* ------------------------------------------------------------------ */

typedef HRESULT (STDMETHODCALLTYPE *Present_t)(IDirect3DDevice8 *,
                                               const RECT *, const RECT *,
                                               HWND, const RGNDATA *);

static Present_t real_Present;

/* Journey log: one line per Present with the async key state of the
 * keys the port's Input model models (arrows, Z/X/C, Enter, Shift).
 * Written next to the frames as journey.log; the port's replay reads
 * the same lines to walk the identical input path. */
static FILE *g_journey;
static void log_journey(void)
{
    if (!g_journey) {
        char path[MAX_PATH];
        snprintf(path, sizeof(path), "%s/journey.log", g_dir);
        g_journey = fopen(path, "w");
        if (!g_journey)
            return;
    }
    static const int keys[] = {
        VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN,
        VK_RETURN, VK_SHIFT, 'Z', 'X', 'C',
    };
    fprintf(g_journey, "%u", g_seq);
    for (unsigned i = 0; i < sizeof(keys) / sizeof(keys[0]); i++)
        fprintf(g_journey, " %d", (GetAsyncKeyState(keys[i]) >> 15) & 1);
    fputc('\n', g_journey);
    fflush(g_journey);
}

typedef HRESULT (STDMETHODCALLTYPE *UnlockRect_t)(IDirect3DTexture8 *, UINT);
static UnlockRect_t real_UnlockRect;
#define TEX_PENDING_MAX 4096
static IDirect3DTexture8 *g_pending[TEX_PENDING_MAX];
static unsigned g_pending_n;
static void dump_surf(IDirect3DSurface8 *surf, unsigned seq);
static IDirect3DSurface8 *g_surf_pending[4096];
static unsigned g_surf_pending_n;
static void dump_pending_textures(void);
static void dump_pending_textures(void);

static HRESULT STDMETHODCALLTYPE hooked_Present(IDirect3DDevice8 *self,
                                                const RECT *src,
                                                const RECT *dst,
                                                HWND dst_window_override,
                                                const RGNDATA *dirty)
{
    g_seq++;
    dump_pending_textures();
    log_journey();
    if (g_written < g_max && (g_seq - 1) % g_every == 0)
        capture_frame(self);

    return real_Present(self, src, dst, dst_window_override, dirty);
}

/* ------------------------------------------------------------------ */
/* Vtable patch: swap the Present slot on a freshly created device     */
/* ------------------------------------------------------------------ */

/* IDirect3DDevice8 vtable (from d3d8.h):
 *   0 QueryInterface  1 AddRef  2 Release
 *   3 TestCooperativeLevel            4 GetAvailableTextureMem
 *   5 ResourceManagerDiscardBytes     6 GetDirect3D
 *   7 GetDeviceCaps                   8 GetDisplayMode
 *   9 GetCreationParameters          10 SetCursorProperties
 *   11 SetCursorPosition             12 ShowCursor
 *   13 CreateAdditionalSwapChain     14 Reset
 *   15 Present
 */
#define VTBL_SLOT_PRESENT 15
/* SetTextureStageState is the device vtable's 65th method (slot 64):
 * counted from mingw-w64's d3d8.h IDirect3DDevice8 declaration order. */
#define VTBL_SLOT_SETTSS 63
typedef HRESULT (STDMETHODCALLTYPE *SetTSS_t)(IDirect3DDevice8 *,
                                              DWORD, DWORD, DWORD);
static SetTSS_t real_SetTSS;
static FILE *g_tss_log;

static HRESULT STDMETHODCALLTYPE hooked_SetTSS(IDirect3DDevice8 *self,
                                               DWORD stage, DWORD type,
                                               DWORD value)
{
    if (g_tss_log) {
        fprintf(g_tss_log, "stage %lu type %lu value %lu\n",
                (unsigned long)stage, (unsigned long)type,
                (unsigned long)value);
        fflush(g_tss_log);
    }
    return real_SetTSS(self, stage, type, value);
}

/* ------------------------------------------------------------------ */
/* Pending uploads: UnlockRect only records the pointer; the dump runs
 * in hooked_Present, whose Lock+IO path is proven safe (it captures
 * every frame without freezing). Nested LockRect inside the game's
 * own UnlockRect is what froze the earlier attempt. */
#define TEX_PENDING_MAX 4096
static IDirect3DTexture8 *g_pending[TEX_PENDING_MAX];
static unsigned g_pending_n;

static void dump_texture(IDirect3DTexture8 *tex, unsigned seq)
{
    D3DSURFACE_DESC desc;
    D3DLOCKED_RECT lr;
    char path[MAX_PATH];
    if (FAILED(tex->lpVtbl->GetLevelDesc(tex, 0, &desc)))
        return;
    if (FAILED(tex->lpVtbl->LockRect(tex, 0, &lr, NULL, D3DLOCK_READONLY)))
        return;
    snprintf(path, sizeof(path), "%s/tex%03u_%ux%u.fmt%u.raw",
             g_dir, seq, desc.Width, desc.Height, desc.Format);
    FILE *f = fopen(path, "wb");
    if (f) {
        UINT bpp = desc.Format == D3DFMT_A8R8G8B8 ? 4 :
                   desc.Format == D3DFMT_X8R8G8B8 ? 4 :
                   desc.Format == D3DFMT_R5G6B5 ? 2 :
                   desc.Format == D3DFMT_A1R5G5B5 ? 2 : 4;
        for (UINT y = 0; y < desc.Height; y++)
            fwrite((const char *)lr.pBits + y * lr.Pitch, 1,
                   (size_t)desc.Width * bpp, f);
        fclose(f);
    }
    tex->lpVtbl->UnlockRect(tex, 0);
}

static HRESULT STDMETHODCALLTYPE hooked_UnlockRect(IDirect3DTexture8 *tex, UINT level)
{
    if (level == 0 && g_pending_n < TEX_PENDING_MAX)
        g_pending[g_pending_n++] = tex;
    return real_UnlockRect(tex, level);
}

static void dump_pending_textures(void)
{
    for (unsigned i = 0; i < g_pending_n; i++)
        dump_texture(g_pending[i], g_tex_seq++);
    g_pending_n = 0;
    for (unsigned i = 0; i < g_surf_pending_n; i++)
        dump_surf(g_surf_pending[i], g_tex_seq++);
    g_surf_pending_n = 0;
}
/* Texture capture: patch each created texture's UnlockRect so the
 * pixels the game uploads land in a dump file. The 3.7% boot-screen
 * residue could be an alpha/colour transform applied at upload; this
 * sees the VRAM-side truth. */
#define VTBL_SLOT_CREATETEX 20
typedef HRESULT (STDMETHODCALLTYPE *CreateTexture_t)(IDirect3DDevice8 *,
        UINT, UINT, UINT, DWORD, D3DFORMAT, D3DPOOL, IDirect3DTexture8 **);
static CreateTexture_t real_CreateTexture;

#define TEX_VTBL_UNLOCKRECT 17

/* CopyRects: the game's sprite-upload path (CreateTexture's dumps
 * came up empty, so the pixels move surface-to-surface here). Slot 28
 * of the device vtable (counted from d3d8.h). Dump the source surface
 * of each call. */
#define VTBL_SLOT_COPYRECTS 28
typedef HRESULT (STDMETHODCALLTYPE *CopyRects_t)(IDirect3DDevice8 *,
        IDirect3DSurface8 *, const RECT *, UINT, IDirect3DSurface8 *,
        const POINT *);
static CopyRects_t real_CopyRects;
static unsigned g_copy_seq;

static HRESULT STDMETHODCALLTYPE hooked_CopyRects(
    IDirect3DDevice8 *self, IDirect3DSurface8 *src, const RECT *src_rects,
    UINT count, IDirect3DSurface8 *dst, const POINT *dst_points)
{
    if (src && g_copy_seq < 64) {
        D3DSURFACE_DESC desc;
        D3DLOCKED_RECT lr;
        char path[MAX_PATH];
        if (SUCCEEDED(src->lpVtbl->GetDesc(src, &desc)) &&
            SUCCEEDED(src->lpVtbl->LockRect(src, &lr, NULL, D3DLOCK_READONLY))) {
            snprintf(path, sizeof(path), "%s/copy%03u_%ux%u.fmt%u.raw",
                     g_dir, g_copy_seq++, desc.Width, desc.Height, desc.Format);
            FILE *f = fopen(path, "wb");
            if (f) {
                UINT bpp = desc.Format == D3DFMT_A8R8G8B8 ? 4 :
                           desc.Format == D3DFMT_X8R8G8B8 ? 4 :
                           desc.Format == D3DFMT_R5G6B5 ? 2 :
                           desc.Format == D3DFMT_A1R5G5B5 ? 2 : 4;
                for (UINT y = 0; y < desc.Height; y++)
                    fwrite((const char *)lr.pBits + y * lr.Pitch, 1,
                           (size_t)desc.Width * bpp, f);
                fclose(f);
            }
            src->lpVtbl->UnlockRect(src);
        }
    }
    return real_CopyRects(self, src, src_rects, count, dst, dst_points);
}

/* SetRenderState: the game's blend/alpha config. Slot 50 (counted
 * from d3d8.h's device declaration). One line per unique state. */
#define VTBL_SLOT_SETRS 50
typedef HRESULT (STDMETHODCALLTYPE *SetRS_t)(IDirect3DDevice8 *, DWORD, DWORD);
static SetRS_t real_SetRS;
static FILE *g_rs_log;

static HRESULT STDMETHODCALLTYPE hooked_SetRS(IDirect3DDevice8 *self,
                                              DWORD state, DWORD value)
{
    if (g_rs_log) {
        fprintf(g_rs_log, "rs %lu = %lu\n", (unsigned long)state,
                (unsigned long)value);
        fflush(g_rs_log);
    }
    return real_SetRS(self, state, value);
}

#define TEX_VTBL_GETSURFACE 15
typedef HRESULT (STDMETHODCALLTYPE *GetSurfaceLevel_t)(IDirect3DTexture8 *,
        UINT, IDirect3DSurface8 **);
static GetSurfaceLevel_t real_GetSurfaceLevel;
static int g_surface_patched;

#define SURF_PENDING_MAX 4096
static IDirect3DSurface8 *g_surf_pending[SURF_PENDING_MAX];
static unsigned g_surf_pending_n;

typedef HRESULT (STDMETHODCALLTYPE *SurfUnlock_t)(IDirect3DSurface8 *, UINT);
static SurfUnlock_t real_SurfUnlock;

/* The locked data is valid only between LockRect and UnlockRect, so
 * record the lock's pBits/pitch at LockRect and copy out at UnlockRect
 * (before forwarding) — no nested locks, no re-Lock at Present. */
typedef HRESULT (STDMETHODCALLTYPE *SurfLock_t)(IDirect3DSurface8 *,
        D3DLOCKED_RECT *, const RECT *, DWORD);
static SurfLock_t real_SurfLock;
static struct { const void *bits; int pitch; UINT w; UINT h; UINT fmt; }
    g_last_lock;
static unsigned g_surf_seq;

static HRESULT STDMETHODCALLTYPE hooked_SurfLock(IDirect3DSurface8 *surf,
        D3DLOCKED_RECT *lr, const RECT *rect, DWORD flags)
{
    static int n_locks;
    if (n_locks < 3)
        fprintf(stderr, "d3d8_hook: SurfLock fired (call %u)\n", n_locks + 1);
    n_locks++;
    HRESULT hr = real_SurfLock(surf, lr, rect, flags);
    if (SUCCEEDED(hr) && lr && lr->pBits) {
        D3DSURFACE_DESC desc;
        if (SUCCEEDED(surf->lpVtbl->GetDesc(surf, &desc))) {
            g_last_lock.bits = lr->pBits;
            g_last_lock.pitch = (int)lr->Pitch;
            g_last_lock.w = desc.Width;
            g_last_lock.h = desc.Height;
            g_last_lock.fmt = desc.Format;
        }
    }
    return hr;
}

static HRESULT STDMETHODCALLTYPE hooked_SurfUnlock(IDirect3DSurface8 *surf,
                                                   UINT level)
{
    if (level == 0 && g_last_lock.bits && g_surf_seq < 400) {
        char path[MAX_PATH];
        snprintf(path, sizeof(path), "%s/surf%03u_%ux%u.fmt%u.raw",
                 g_dir, g_surf_seq++, g_last_lock.w, g_last_lock.h,
                 g_last_lock.fmt);
        FILE *f = fopen(path, "wb");
        if (f) {
            UINT bpp = g_last_lock.fmt == D3DFMT_A8R8G8B8 ? 4 :
                       g_last_lock.fmt == D3DFMT_X8R8G8B8 ? 4 :
                       g_last_lock.fmt == D3DFMT_R5G6B5 ? 2 :
                       g_last_lock.fmt == D3DFMT_A1R5G5B5 ? 2 : 4;
            for (UINT y = 0; y < g_last_lock.h; y++)
                fwrite((const char *)g_last_lock.bits + (size_t)y * g_last_lock.pitch,
                       1, (size_t)g_last_lock.w * bpp, f);
            fclose(f);
        }
        g_last_lock.bits = NULL;
    }
    return real_SurfUnlock(surf, level);
}

static HRESULT STDMETHODCALLTYPE hooked_GetSurfaceLevel(
    IDirect3DTexture8 *tex, UINT level, IDirect3DSurface8 **out)
{
    HRESULT hr = real_GetSurfaceLevel(tex, level, out);
    if (SUCCEEDED(hr) && out && *out && !g_surface_patched) {
        void **vt = *(void ***)*out;
        DWORD old_protect;
        if (vt[13] != (void *)hooked_SurfUnlock &&
            VirtualProtect(&vt[12], 2 * sizeof(void *),
                           PAGE_EXECUTE_READWRITE, &old_protect)) {
            real_SurfUnlock = (SurfUnlock_t)vt[13];
            real_SurfLock = (SurfLock_t)vt[12];
            vt[13] = (void *)hooked_SurfUnlock;
            vt[12] = (void *)hooked_SurfLock;
            VirtualProtect(&vt[13], sizeof(void *),
                           old_protect, &old_protect);
            g_surface_patched = 1;
            fprintf(stderr, "d3d8_hook: surface UnlockRect hooked\n");
        }
    }
    return hr;
}

static void dump_surf(IDirect3DSurface8 *surf, unsigned seq)
{
    D3DSURFACE_DESC desc;
    D3DLOCKED_RECT lr;
    char path[MAX_PATH];
    if (FAILED(surf->lpVtbl->GetDesc(surf, &desc)))
        return;
    if (FAILED(surf->lpVtbl->LockRect(surf, &lr, NULL, D3DLOCK_READONLY)))
        return;
    snprintf(path, sizeof(path), "%s/surf%03u_%ux%u.fmt%u.raw",
             g_dir, seq, desc.Width, desc.Height, desc.Format);
    FILE *f = fopen(path, "wb");
    if (f) {
        UINT bpp = desc.Format == D3DFMT_A8R8G8B8 ? 4 :
                   desc.Format == D3DFMT_X8R8G8B8 ? 4 :
                   desc.Format == D3DFMT_R5G6B5 ? 2 :
                   desc.Format == D3DFMT_A1R5G5B5 ? 2 : 4;
        for (UINT y = 0; y < desc.Height; y++)
            fwrite((const char *)lr.pBits + y * lr.Pitch, 1,
                   (size_t)desc.Width * bpp, f);
        fclose(f);
    }
    surf->lpVtbl->UnlockRect(surf);
}
/* UpdateTexture: GM8.1 may upload its systemmem textures through
 * UpdateTexture rather than surface LockRect. Dump the source texture
 * (the true uploaded pixels) at level 0. Slot 29. */
#define VTBL_SLOT_UPDATETEX 29
typedef HRESULT (STDMETHODCALLTYPE *UpdateTexture_t)(IDirect3DDevice8 *,
        IDirect3DBaseTexture8 *, IDirect3DBaseTexture8 *);
static UpdateTexture_t real_UpdateTexture;

static HRESULT STDMETHODCALLTYPE hooked_UpdateTexture(
    IDirect3DDevice8 *self, IDirect3DBaseTexture8 *src,
    IDirect3DBaseTexture8 *dst)
{
    if (src && g_tex_seq < 4000) {
        IDirect3DTexture8 *tex = NULL;
        if (SUCCEEDED(src->lpVtbl->QueryInterface(src,
                &my_IID_IDirect3DTexture8, (void **)&tex)) && tex) {
            dump_texture(tex, g_tex_seq++);
            tex->lpVtbl->Release(tex);
        }
    }
    return real_UpdateTexture(self, src, dst);
}

#define TEX_VTBL_LOCKRECT 16
typedef HRESULT (STDMETHODCALLTYPE *LockRect_t)(IDirect3DTexture8 *, UINT,
        D3DLOCKED_RECT *, const RECT *, DWORD);
static LockRect_t real_LockRect;
static unsigned g_locks;

static HRESULT STDMETHODCALLTYPE hooked_LockRect(IDirect3DTexture8 *tex,
        UINT level, D3DLOCKED_RECT *lr, const RECT *rect, DWORD flags)
{
    if (g_locks < 12) {
        fprintf(stderr, "d3d8_hook: tex LockRect level %u flags %lx\n",
                level, (unsigned long)flags);
    }
    g_locks++;
    return real_LockRect(tex, level, lr, rect, flags);
}

#define TEX_VTBL_SETTEXTURE 62
typedef HRESULT (STDMETHODCALLTYPE *SetTexture_t)(IDirect3DDevice8 *, DWORD,
        IDirect3DBaseTexture8 *);
static SetTexture_t real_SetTexture;
static unsigned g_binds;

static HRESULT STDMETHODCALLTYPE hooked_SetTexture(IDirect3DDevice8 *self,
        DWORD stage, IDirect3DBaseTexture8 *tex)
{
    if (tex && g_binds < 24) {
        D3DSURFACE_DESC desc;
        IDirect3DTexture8 *t8 = NULL;
        if (SUCCEEDED(tex->lpVtbl->QueryInterface(tex,
                &my_IID_IDirect3DTexture8, (void **)&t8)) && t8) {
            if (SUCCEEDED(t8->lpVtbl->GetLevelDesc(t8, 0, &desc))) {
                fprintf(stderr, "d3d8_hook: SetTexture stage %lu %ux%u fmt %u\n",
                        (unsigned long)stage, desc.Width, desc.Height,
                        desc.Format);
                g_binds++;
            }
            t8->lpVtbl->Release(t8);
        }
    }
    return real_SetTexture(self, stage, tex);
}

#define VTBL_SLOT_DRAWUP 72
typedef HRESULT (STDMETHODCALLTYPE *DrawUP_t)(IDirect3DDevice8 *,
        DWORD, UINT, const void *, UINT);
static DrawUP_t real_DrawPrimitiveUP;
static unsigned g_drawup;

static HRESULT STDMETHODCALLTYPE hooked_DrawPrimitiveUP(
    IDirect3DDevice8 *self, DWORD pt, UINT count, const void *data, UINT stride)
{
    if (g_drawup < 8) {
        fprintf(stderr,
                "d3d8_hook: DrawPrimitiveUP type %lu count %lu stride %lu\n",
                (unsigned long)pt, (unsigned long)count,
                (unsigned long)stride);
        /* The first quad's vertices: x, y, z, rhw, colour, u, v (FVF). */
        const float *v = data;
        for (UINT i = 0; i < count && i < 4; i++) {
            fprintf(stderr, "  v%u: %+.1f %+.1f col %08lx\n", i,
                    v[i * (stride / 4)], v[i * (stride / 4) + 1],
                    stride >= 20 ? (unsigned long)((const DWORD *)v)[i * (stride / 4) + 3] : 0ul);
        }
        g_drawup++;
    }
    return real_DrawPrimitiveUP(self, pt, count, data, stride);
}

static HRESULT STDMETHODCALLTYPE hooked_CreateTexture(
    IDirect3DDevice8 *self, UINT w, UINT h, UINT levels, DWORD usage,
    D3DFORMAT fmt, D3DPOOL pool, IDirect3DTexture8 **out_tex)
{
    HRESULT hr = real_CreateTexture(self, w, h, levels, usage, fmt, pool,
                                    out_tex);
    if (SUCCEEDED(hr) && out_tex && *out_tex) {
        fprintf(stderr, "d3d8_hook: CreateTexture %ux%u fmt %u pool %u -> %p\n",
                w, h, fmt, pool, (void *)*out_tex);
        void **vt = *(void ***)*out_tex;
        DWORD old_protect;
        if (vt[TEX_VTBL_UNLOCKRECT] != (void *)hooked_UnlockRect &&
            VirtualProtect(&vt[TEX_VTBL_UNLOCKRECT], 3 * sizeof(void *),
                           PAGE_EXECUTE_READWRITE, &old_protect)) {
            real_UnlockRect = (UnlockRect_t)vt[TEX_VTBL_UNLOCKRECT];
            real_GetSurfaceLevel = (GetSurfaceLevel_t)vt[TEX_VTBL_GETSURFACE];
            real_LockRect = (LockRect_t)vt[TEX_VTBL_LOCKRECT];
            vt[TEX_VTBL_UNLOCKRECT] = (void *)hooked_UnlockRect;
            vt[TEX_VTBL_GETSURFACE] = (void *)hooked_GetSurfaceLevel;
            vt[TEX_VTBL_LOCKRECT] = (void *)hooked_LockRect;
            VirtualProtect(&vt[TEX_VTBL_UNLOCKRECT], 3 * sizeof(void *),
                           old_protect, &old_protect);
        }
    }
    return hr;
}


static void hook_device(IDirect3DDevice8 *dev)
{
    void **vtable = *(void ***)dev;
    DWORD old_protect;

    if (vtable[VTBL_SLOT_PRESENT] == (void *)hooked_Present)
        return;
    real_Present = (Present_t)vtable[VTBL_SLOT_PRESENT];
    real_SetTSS = (SetTSS_t)vtable[VTBL_SLOT_SETTSS];
    real_CreateTexture = (CreateTexture_t)vtable[VTBL_SLOT_CREATETEX];
    real_UpdateTexture = (UpdateTexture_t)vtable[VTBL_SLOT_UPDATETEX];
    real_SetTexture = (SetTexture_t)vtable[TEX_VTBL_SETTEXTURE];
    real_DrawPrimitiveUP = (DrawUP_t)vtable[VTBL_SLOT_DRAWUP];
    real_SetRS = (SetRS_t)vtable[VTBL_SLOT_SETRS];
    real_CopyRects = (CopyRects_t)vtable[VTBL_SLOT_COPYRECTS];

    if (!VirtualProtect(&vtable[VTBL_SLOT_PRESENT],
                        (VTBL_SLOT_DRAWUP + 1 - VTBL_SLOT_PRESENT) * sizeof(void *),
                        PAGE_EXECUTE_READWRITE, &old_protect)) {
        fprintf(stderr, "d3d8_hook: VirtualProtect failed\n");
        return;
    }
    vtable[VTBL_SLOT_PRESENT] = (void *)hooked_Present;
    vtable[VTBL_SLOT_SETTSS] = (void *)hooked_SetTSS;
    vtable[VTBL_SLOT_CREATETEX] = (void *)hooked_CreateTexture;
    vtable[VTBL_SLOT_UPDATETEX] = (void *)hooked_UpdateTexture;
    vtable[TEX_VTBL_SETTEXTURE] = (void *)hooked_SetTexture;
    vtable[VTBL_SLOT_DRAWUP] = (void *)hooked_DrawPrimitiveUP;
    vtable[VTBL_SLOT_SETRS] = (void *)hooked_SetRS;
    vtable[VTBL_SLOT_COPYRECTS] = (void *)hooked_CopyRects;
    VirtualProtect(&vtable[VTBL_SLOT_PRESENT],
                   (VTBL_SLOT_DRAWUP + 1 - VTBL_SLOT_PRESENT) * sizeof(void *),
                   old_protect, &old_protect);
    {
        char path[MAX_PATH];
        snprintf(path, sizeof(path), "%s/tss.log", g_dir);
        g_tss_log = fopen(path, "w");
        snprintf(path, sizeof(path), "%s/rs.log", g_dir);
        g_rs_log = fopen(path, "w");
    }
    fprintf(stderr, "d3d8_hook: Present hooked (slot %d, dir %s, every %u)\n",
            VTBL_SLOT_PRESENT, g_dir, g_every);
}

/* ------------------------------------------------------------------ */
/* IDirect3D8::CreateDevice hook (vtable slot 16)                      */
/* ------------------------------------------------------------------ */

typedef HRESULT (STDMETHODCALLTYPE *CreateDevice_t)(IDirect3D8 *, UINT,
                                                    D3DDEVTYPE, HWND, DWORD,
                                                    D3DPRESENT_PARAMETERS *,
                                                    IDirect3DDevice8 **);

static CreateDevice_t real_CreateDevice;

static HRESULT STDMETHODCALLTYPE hooked_CreateDevice(
    IDirect3D8 *self, UINT adapter, D3DDEVTYPE type, HWND focus,
    DWORD flags, D3DPRESENT_PARAMETERS *pp, IDirect3DDevice8 **out_dev)
{
    fprintf(stderr, "d3d8_hook: backbuffer %ux%u fmt %u, fullscreen %u\n",
            pp->BackBufferWidth, pp->BackBufferHeight, pp->BackBufferFormat,
            (unsigned)pp->Windowed);
    HRESULT hr = real_CreateDevice(self, adapter, type, focus, flags, pp,
                                   out_dev);
    if (SUCCEEDED(hr) && out_dev && *out_dev)
        hook_device(*out_dev);
    return hr;
}

/* IDirect3D8 vtable (from d3d8.h):
 *   0 QueryInterface  1 AddRef  2 Release
 *   3 RegisterSoftwareDevice          4 GetAdapterCount
 *   5 GetAdapterIdentifier            6 GetAdapterModeCount
 *   7 EnumAdapterModes                8 GetAdapterDisplayMode
 *   9 CheckDeviceType                10 CheckDeviceFormat
 *   11 CheckDeviceMultiSampleType    12 CheckDepthStencilMatch
 *   13 GetDeviceCaps                 14 GetAdapterMonitor
 *   15 CreateDevice
 */
#define VTBL_SLOT_CREATEDEVICE 15

static void hook_d3d8(IDirect3D8 *d3d8)
{
    void **vtable = *(void ***)d3d8;
    DWORD old_protect;

    if (vtable[VTBL_SLOT_CREATEDEVICE] == (void *)hooked_CreateDevice)
        return;
    real_CreateDevice = (CreateDevice_t)vtable[VTBL_SLOT_CREATEDEVICE];

    if (!VirtualProtect(&vtable[VTBL_SLOT_CREATEDEVICE], sizeof(void *),
                        PAGE_EXECUTE_READWRITE, &old_protect)) {
        fprintf(stderr, "d3d8_hook: VirtualProtect failed\n");
        return;
    }
    vtable[VTBL_SLOT_CREATEDEVICE] = (void *)hooked_CreateDevice;
    VirtualProtect(&vtable[VTBL_SLOT_CREATEDEVICE], sizeof(void *),
                   old_protect, &old_protect);
    fprintf(stderr, "d3d8_hook: CreateDevice hooked\n");
}

/* ------------------------------------------------------------------ */
/* Exported forwarders (the 5 real d3d8.dll ordinals)                  */
/* ------------------------------------------------------------------ */

__declspec(dllexport)
IDirect3D8 *WINAPI Direct3DCreate8(UINT SDKVersion)
{
    IDirect3D8 *d3d8 = real_Direct3DCreate8(SDKVersion);
    if (d3d8) {
        fprintf(stderr, "d3d8_hook: Direct3DCreate8(%u) -> %p\n",
                SDKVersion, (void *)d3d8);
        hook_d3d8(d3d8);
    }
    return d3d8;
}

__declspec(dllexport) void WINAPI DebugSetMute(void)
{
    real_DebugSetMute();
}

__declspec(dllexport) int WINAPI D3D8GetSWInfo(void)
{
    return real_D3D8GetSWInfo();
}

__declspec(dllexport) HRESULT WINAPI ValidatePixelShader(
    const DWORD *pixelshader, const DWORD *declaredtypes, WINBOOL return_error,
    char *errorstring)
{
    return real_ValidatePixelShader(pixelshader, declaredtypes,
                                    return_error, errorstring);
}

__declspec(dllexport) HRESULT WINAPI ValidateVertexShader(
    const DWORD *vertexshader, const DWORD *declaredtypes, WINBOOL return_error,
    char *errorstring)
{
    return real_ValidateVertexShader(vertexshader, declaredtypes,
                                     return_error, errorstring);
}

/* ------------------------------------------------------------------ */
/* DLL lifetime                                                        */
/* ------------------------------------------------------------------ */

/* Drive the title's Load button from INSIDE the game process: input sent
 * from a second Wine process is not delivered to the game window, so the
 * only reliable synthetic events are the ones the hook itself generates. */
static DWORD WINAPI drive_thread(LPVOID arg)
{
    (void)arg;
    {
        /* Room jump: FUN_004e5668 writes the target room index into the
         * room-state word at 0x006c73cc (PTR_DAT_0058f604) and the transition
         * kind at 0x0058d47c. Setting them directly warps without needing a
         * save the original will accept. */
        const char *room_env = getenv("D3D8_HOOK_ROOM");
        if (room_env && *room_env && !getenv("D3D8_HOOK_PLAY")) {
            int target = atoi(room_env);
            for (unsigned tries = 0; tries < 100; tries++) {
                HWND w = FindWindow("TRunnerForm", NULL);
                RECT r;
                if (w && GetWindowRect(w, &r) && r.right - r.left > 300) break;
                Sleep(200);
            }
            Sleep(1500);
            *(volatile int *)0x006c73cc = target;
            *(volatile int *)0x0058d47c = 0;
            fprintf(stderr, "d3d8_hook: jumped to room %d\n", target);
            {
                void *room0 = *(void **)0x006c73c4;
                if (room0) {
                    void *views = *(void **)((char *)room0 + 0x44);
                    if (views) {
                        int *v = (int *)views;
                        fprintf(stderr, "d3d8_hook: view0 x=%d y=%d w=%d h=%d\n", v[2], v[3], v[4], v[5]);
                    }
                }
            }
            const char *xy = getenv("D3D8_HOOK_PLAYER");
            if (xy && *xy) {
                double x = 0.0, y = 0.0;
                sscanf(xy, "%lf,%lf", &x, &y);
                /* Wait for the destination room's instance lists to be built,
                 * then place the first instance of object slot 0 (Monkey). */
                Sleep(4000);
                void *room = *(void **)0x006c73c4;
                fprintf(stderr, "d3d8_hook: room ptr %p\n", room);
                void *inst = NULL;
                if (room) {
                    /* FUN_004aeee0: room+0x80 holds the per-object instance
                     * pointer arrays; room+0x84 the matching count lists. */
                    void *arrays = *(void **)((char *)room + 0x80);
                    void *counts = *(void **)((char *)room + 0x84);
                    fprintf(stderr, "d3d8_hook: arrays=%p counts=%p\n", arrays, counts);
                    if (!arrays || !counts) return 0;
                    void *arr = *(void **)((char *)arrays + 0);
                    fprintf(stderr, "d3d8_hook: arr=%p\n", arr);
                    if (!arr) return 0;
                    void *cntlist = *(void **)((char *)counts + 0);
                    fprintf(stderr, "d3d8_hook: cntlist=%p\n", cntlist);
                    if (!cntlist) return 0;
                    int count = *(int *)cntlist;
                    inst = *(void **)arr;
                    fprintf(stderr, "d3d8_hook: room=%p arrays=%p count=%d inst=%p\n", room, arrays, count, inst);
                }
                if (inst) {
                    *(volatile double *)((char *)inst + 0x50) = x;
                    *(volatile double *)((char *)inst + 0x58) = y;
                    *(volatile double *)((char *)inst + 0x70) = x;
                    *(volatile double *)((char *)inst + 0x78) = y;
                    fprintf(stderr, "d3d8_hook: placed player at %.1f,%.1f\n", x, y);
                }
            }
            Sleep(9000);
            {
                void *rl = *(void **)0x006c73c4;
                if (rl) {
                    void *vl = *(void **)((char *)rl + 0x44);
                    if (vl) {
                        int *v = (int *)vl;
                        fprintf(stderr, "d3d8_hook: late view0 x=%d y=%d w=%d h=%d\n", v[2], v[3], v[4], v[5]);
                    }
                }
            }
            return 0;
        }
        {
            HWND w = NULL;
            RECT r; POINT pt;
            for (unsigned tries = 0; tries < 100; tries++) {
                w = FindWindow("TRunnerForm", NULL);
                if (w && GetWindowRect(w, &r) && r.right - r.left > 300) break;
                Sleep(200);
            }
            if (w && GetWindowRect(w, &r)) {
                fprintf(stderr, "d3d8_hook: window %ld,%ld-%ld,%ld\n", r.left, r.top, r.right, r.bottom);
            }
            Sleep(700);
            pt.x = 0; pt.y = 0;
            if (w) ClientToScreen(w, &pt);
            fprintf(stderr, "d3d8_hook: client origin %ld,%ld\n", pt.x, pt.y);
            {
                const char *play = getenv("D3D8_HOOK_PLAY");
                int cx = play ? 160 : 435, cy = 272;
                SetCursorPos(pt.x + cx, pt.y + cy);
            }
        }
        SetForegroundWindow(FindWindow("TRunnerForm", NULL));
        Sleep(120);
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        Sleep(150);
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
        fprintf(stderr, "d3d8_hook: click Load\n");
    }
    Sleep(1800);
    {
        const char *name = getenv("D3D8_HOOK_SAVE");
        if (getenv("D3D8_HOOK_PLAY")) {
            const char *room_env = getenv("D3D8_HOOK_ROOM");
            /* Click the edit field on the name screen before typing. */
            Sleep(2500);
            {
                HWND w = FindWindow("TRunnerForm", NULL);
                POINT pt = {0, 0};
                if (w) ClientToScreen(w, &pt);
                SetCursorPos(pt.x + 430, pt.y + 110);
                Sleep(150);
                mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                Sleep(120);
                mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            }
            const char *name = getenv("D3D8_HOOK_SAVE");
            if (!name) name = "TESTER";
            for (const char *p = name; *p; p++) {
                short vk = VkKeyScan((unsigned char)*p);
                if (vk != -1) {
                    keybd_event((BYTE)vk, 0, 0, 0);
                    Sleep(40);
                    keybd_event((BYTE)vk, 0, KEYEVENTF_KEYUP, 0);
                    Sleep(60);
                }
            }
            /* The name screen's Play button is at client (306,390). */
            HWND w = FindWindow("TRunnerForm", NULL);
            POINT pt = {0, 0};
            if (w) ClientToScreen(w, &pt);
            SetCursorPos(pt.x + 306, pt.y + 390);
            Sleep(150);
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
            Sleep(120);
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            fprintf(stderr, "d3d8_hook: play flow typed %s and pressed Play\n", name);
            if (room_env && *room_env) {
                Sleep(9000);
                *(volatile int *)0x006c73cc = atoi(room_env);
                *(volatile int *)0x0058d47c = 0;
                fprintf(stderr, "d3d8_hook: carried player jumped to room %s\n", room_env);
            }
            return 0;
        }
        if (!name) name = "tes";
        for (const char *p = name; *p; p++) {
            short vk = VkKeyScan((unsigned char)*p);
            if (vk != -1) {
                keybd_event((BYTE)vk, 0, 0, 0);
                Sleep(40);
                keybd_event((BYTE)vk, 0, KEYEVENTF_KEYUP, 0);
                Sleep(60);
            }
        }
        keybd_event(VK_RETURN, 0, 0, 0);
        Sleep(60);
        keybd_event(VK_RETURN, 0, KEYEVENTF_KEYUP, 0);
        fprintf(stderr, "d3d8_hook: typed %s and confirmed\n", name);
    }
    return 0;
}

static void read_env(void)
{
    const char *s;

    if ((s = getenv("D3D8_HOOK_DIR")) && *s) {
        strncpy(g_dir, s, sizeof(g_dir) - 1);
        g_dir[sizeof(g_dir) - 1] = '\0';
    }
    if ((s = getenv("D3D8_HOOK_EVERY")) && *s)
        g_every = (unsigned)strtoul(s, NULL, 0);
    if (g_every == 0)
        g_every = 1;
    if ((s = getenv("D3D8_HOOK_MAX")) && *s)
        g_max = (unsigned)strtoul(s, NULL, 0);
    if (g_max == 0)
        g_max = 1;
    g_drive = getenv("D3D8_HOOK_DRIVE") != NULL;
    if (g_drive) CreateThread(NULL, 0, drive_thread, NULL, 0, NULL);
}

BOOL WINAPI DllMain(HINSTANCE inst, DWORD reason, LPVOID reserved)
{
    (void)reserved;

    if (reason != DLL_PROCESS_ATTACH)
        return TRUE;

    DisableThreadLibraryCalls(inst);
    read_env();

    /* The real d3d8.dll sits next to us under its renamed file. */
    g_real_d3d8 = LoadLibraryA("d3d8_real.dll");
    if (!g_real_d3d8) {
        fprintf(stderr, "d3d8_hook: cannot load d3d8_real.dll\n");
        return FALSE;
    }

#define BIND(name) \
    real_##name = (void *)GetProcAddress(g_real_d3d8, #name); \
    if (!real_##name) { \
        fprintf(stderr, "d3d8_hook: missing export " #name "\n"); \
        return FALSE; \
    }
    BIND(Direct3DCreate8)
    BIND(DebugSetMute)
    BIND(D3D8GetSWInfo)
    BIND(ValidatePixelShader)
    BIND(ValidateVertexShader)
#undef BIND

    fprintf(stderr, "d3d8_hook: loaded (dir %s, every %u, max %u)\n",
            g_dir, g_every, g_max);
    return TRUE;
}
