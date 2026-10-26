// Oracle capture tool: dumps the game window's client pixels to a BMP from
// inside wine. Finds the TRunnerForm window by title, BitBlts its client
// area, writes a top-down 32-bit BMP.
//
//   capture.exe <out.bmp> [delay_ms]
//
// STATUS (2026-10-26, parity-audit step 6): this GDI path is DEAD for the
// original's D3D8 output — Wine isolates the D3D swapchain from GDI, so
// every BitBlt variant returns all-black pixels. The working capture path
// is the in-process Present hook: tools/d3d8_hook/ (d3d8_hook.dll, injected
// with WINEDLLOVERRIDES="d3d8=n" plus a d3d8_real.dll copy; see that
// directory's README). Keep this tool for GDI-rendered windows only.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

static void write_bmp(const char *path, int w, int h, const unsigned char *bgra)
{
    FILE *f = fopen(path, "wb");
    if (!f) { fprintf(stderr, "cannot open %s\n", path); return; }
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
    // BMP rows are bottom-up; our buffer is top-down, so write reversed.
    for (int y = h - 1; y >= 0; y--)
        fwrite(bgra + y * row, 1, row, f);
    fclose(f);
}

int main(int argc, char **argv)
{
    const char *out = argc > 1 ? argv[1] : "shot.bmp";
    int delay = argc > 2 ? atoi(argv[2]) : 0;
    if (delay > 0) Sleep(delay);
    HWND wnd = FindWindow("TRunnerForm", NULL);
    if (!wnd) {
        fprintf(stderr, "TRunnerForm not found\n");
        return 1;
    }
    HDC wdc = GetWindowDC(wnd);
    if (!wdc) { fprintf(stderr, "GetWindowDC failed\n"); return 1; }
    RECT r;
    GetWindowRect(wnd, &r);
    int w = r.right - r.left, h = r.bottom - r.top;
    HDC mdc = CreateCompatibleDC(wdc);
    HBITMAP bmp = CreateCompatibleBitmap(wdc, w, h);
    HGDIOBJ old = SelectObject(mdc, bmp);
    BitBlt(mdc, 0, 0, w, h, wdc, 0, 0, SRCCOPY);
    BITMAPINFO bi = {0};
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    GetDIBits(mdc, bmp, 0, h, NULL, &bi, DIB_RGB_COLORS);
    unsigned char *px = malloc(w * h * 4);
    bi.bmiHeader.biHeight = h;
    GetDIBits(mdc, bmp, 0, h, px, &bi, DIB_RGB_COLORS);
    write_bmp(out, w, h, px);
    free(px);
    SelectObject(mdc, old);
    DeleteObject(bmp);
    DeleteDC(mdc);
    ReleaseDC(wnd, wdc);
    return 0;
}
