/* test_z_value.c — the layer's z pointer must reference a real double.
 * data.csv resolves PTR_DAT_0058f904 to DAT_0058d360; the twin used to keep
 * it null while its transcribed vertex writers dereference it.
 */
#include <stdint.h>
#include <stdio.h>

extern uint8_t DAT_0058d35c;
extern void *PTR_DAT_0058f904;
extern void FUN_0049e774(double value);
extern double DAT_0058d360;
extern uint32_t DAT_006c732c;
extern uint32_t DAT_006c7344;
extern void FUN_004a360c(uint32_t, uint32_t, uint32_t,
                         double, double, double, double, double, double,
                         double, double, double, double, double, double);

int main(void) {
    if (PTR_DAT_0058f904 != &DAT_0058d360) {
        fprintf(stderr, "z pointer does not resolve to DAT_0058d360\n");
        return 1;
    }
    if (DAT_0058d360 != 0.0) {
        fprintf(stderr, "default z is not zero\n");
        return 1;
    }
    // The full vertex writer needs a D3D device vtable, which the twin does
    // not provide; what matters here is that the pointer the writer reads is
    // a real, shared double rather than null.
    DAT_0058d360 = 3.0;
    if (*(double *)PTR_DAT_0058f904 != 3.0) {
        fprintf(stderr, "the z pointer does not observe the value\n");
        return 1;
    }
    DAT_0058d35c = 1;
    FUN_0049e774(3.5);
    if (*(double *)PTR_DAT_0058f904 != 3.5) {
        fprintf(stderr, "z setter did not store the value\n");
        return 1;
    }
    FUN_0049e774(99999.0);
    if (*(double *)PTR_DAT_0058f904 != 16000.0) {
        fprintf(stderr, "upper clamp failed\n");
        return 1;
    }
    FUN_0049e774(-99999.0);
    if (*(double *)PTR_DAT_0058f904 != -16000.0) {
        fprintf(stderr, "lower clamp failed\n");
        return 1;
    }
    DAT_0058d35c = 0;
    FUN_0049e774(42.0);
    if (*(double *)PTR_DAT_0058f904 != 0.0) {
        fprintf(stderr, "disabled flag did not clear z\n");
        return 1;
    }
    printf("z pointer/setter ok\n");
    return 0;
}
