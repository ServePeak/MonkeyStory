/* test_vm.c's driver: run the VM wave's self-tests. */
#include <stdio.h>
int twin_test_vm(void);
int twin_test_vm_failures(void);
int main(void) {
    twin_test_vm();
    printf("vm tests: %d failure(s)\n", twin_test_vm_failures());
    return twin_test_vm_failures() != 0;
}
