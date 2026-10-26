/* d3d8_probe.c — minimal D3D8 consumer: creates a device via d3d8.dll,
 * presents a few times, exits. Used to exercise d3d8_hook.dll under Wine.
 *
 * Build: i686-w64-mingw32-gcc -o d3d8_probe.exe d3d8_probe.c -ld3d8
 */
#include <windows.h>
#include <d3d8.h>
#include <stdio.h>

int main(void)
{
    IDirect3D8 *d3d8 = Direct3DCreate8(D3D_SDK_VERSION);
    if (!d3d8) {
        fprintf(stderr, "probe: Direct3DCreate8 failed\n");
        return 1;
    }
    fprintf(stderr, "probe: d3d8 = %p\n", (void *)d3d8);

    HWND wnd = CreateWindowExA(0, "STATIC", "probe", WS_OVERLAPPEDWINDOW,
                               0, 0, 320, 240, NULL, NULL, NULL, NULL);
    if (!wnd) {
        fprintf(stderr, "probe: CreateWindowEx failed\n");
        return 1;
    }

    D3DPRESENT_PARAMETERS pp;
    ZeroMemory(&pp, sizeof(pp));
    pp.Windowed            = TRUE;
    pp.SwapEffect          = D3DSWAPEFFECT_COPY;
    pp.BackBufferFormat    = D3DFMT_UNKNOWN;
    pp.hDeviceWindow       = wnd;
    pp.FullScreen_PresentationInterval = D3DPRESENT_INTERVAL_DEFAULT;

    IDirect3DDevice8 *dev = NULL;
    HRESULT hr = IDirect3D8_CreateDevice(d3d8, D3DADAPTER_DEFAULT,
                                         D3DDEVTYPE_HAL, wnd,
                                         D3DCREATE_SOFTWARE_VERTEXPROCESSING,
                                         &pp, &dev);
    if (FAILED(hr)) {
        /* REF device fallback: HAL can be missing on a headless host. */
        hr = IDirect3D8_CreateDevice(d3d8, D3DADAPTER_DEFAULT,
                                     D3DDEVTYPE_REF, wnd,
                                     D3DCREATE_SOFTWARE_VERTEXPROCESSING,
                                     &pp, &dev);
    }
    if (FAILED(hr)) {
        fprintf(stderr, "probe: CreateDevice failed hr=0x%08lx\n",
                (unsigned long)hr);
        return 1;
    }
    fprintf(stderr, "probe: device = %p\n", (void *)dev);

    for (unsigned i = 0; i < 5; i++) {
        IDirect3DDevice8_Clear(dev, 0, NULL, D3DCLEAR_TARGET,
                               0xFF0000FF | (i << 8), 1.0f, 0);
        IDirect3DDevice8_BeginScene(dev);
        IDirect3DDevice8_EndScene(dev);
        hr = IDirect3DDevice8_Present(dev, NULL, NULL, NULL, NULL);
        fprintf(stderr, "probe: Present %u -> hr=0x%08lx\n", i,
                (unsigned long)hr);
        if (FAILED(hr))
            break;
        Sleep(100);
    }

    IDirect3DDevice8_Release(dev);
    IDirect3D8_Release(d3d8);
    fprintf(stderr, "probe: done\n");
    return 0;
}
