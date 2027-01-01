// Reads dumper_test.bin (written by simple_prog.c) into the packed struct S
// from simple_prog.h and checks every field.
#include <stdio.h>
#include <string.h>
#include "simple_prog.h"

#define CHECK(cond)                                         \
    do {                                                    \
        if (!(cond)) {                                      \
            fprintf(stderr, "check failed: %s\n", #cond);   \
            return 1;                                       \
        }                                                   \
    } while (0)

int main(int argc, char **argv)
{
    struct S s;
    FILE *f = argc > 1 ? fopen(argv[1], "rb") : NULL;
    CHECK(f != NULL);
    CHECK(fread(&s, 1, sizeof(s), f) == sizeof(s));
    fclose(f);

    for (int i = 0; i < 2; i++)
        for (int j = 0; j < 3; j++)
            for (int k = 0; k < 4; k++)
                CHECK(s.arr1[i][j][k] == (i << 16) + (j << 8) + k);
    CHECK(strcmp(s.str, "A-String") == 0);
    for (int i = 0; i < 10; i++) {
        char want[20];
        snprintf(want, sizeof(want), "hello %d", i);
        CHECK(strcmp(s.str_arr[i], want) == 0);
    }
    CHECK(s.ft == 1.23f);
    CHECK(s.dbl == 4.56);
    CHECK(s.u8v == 0x12 && s.i8v == -0x12);
    CHECK(s.u16v == 0x1234 && s.i16v == -0x1234);
    CHECK(s.u32v == 0x12345678 && s.i32v == -0x12345678);
    CHECK(s.u64v == 0x123456789abcdef0ULL && s.i64v == -0x123456789abcdef0LL);
    CHECK(s.e == 2); // E_C
    return 0;
}
