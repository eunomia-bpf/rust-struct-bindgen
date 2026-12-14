// Round-trips structs through the cJSON functions of `--lang c-json`:
// struct event and struct event3 from source.bpf.o (c-struct-bindgen's
// marshal_json_test), and struct S read from dumper_test.bin.
#include <stdio.h>
#include <string.h>
#include "source-json.h"
#include "simple_prog-json.h"

#define CHECK(cond)                                         \
    do {                                                    \
        if (!(cond)) {                                      \
            fprintf(stderr, "check failed: %s\n", #cond);   \
            return 1;                                       \
        }                                                   \
    } while (0)

int main(int argc, char **argv)
{
    struct event e, e_out;
    memset(&e, 0, sizeof(e));
    memset(&e_out, 0, sizeof(e_out));
    e.pid = 4294967295u;
    e.tpid = 42;
    e.sig = -9;
    e.ret = -1;
    memcpy(e.comm, "sixteen-chars-ab", 16); // fills comm, no NUL
    char *json = marshal_struct_event__to_json_str(&e);
    CHECK(json != NULL);
    printf("%s\n", json);
    CHECK(strcmp(json, "{\"pid\":4294967295,\"tpid\":42,\"sig\":-9,\"ret\":-1,"
                       "\"comm\":\"sixteen-chars-ab\"}") == 0);
    CHECK(unmarshal_struct_event__from_json_str(&e_out, json) == &e_out);
    cJSON_free(json);
    CHECK(memcmp(&e, &e_out, sizeof(e)) == 0);

    struct event3 e3, e3_out;
    memset(&e3, 0, sizeof(e3));
    memset(&e3_out, 0, sizeof(e3_out));
    e3.e2.unused_ptr = 0xffffffffffffff00ULL;
    e3.e2.x = 1.5f;
    e3.e2.y = -0.1;
    e3.e2.z = 7;
    e3.e2.a = INT64_MIN;
    for (int i = 0; i < 16; i++)
        e3.e2.comm[i] = (int16_t)(i * -1000);
    e3.g = 3.25;
    json = marshal_struct_event3__to_json_str(&e3);
    CHECK(json != NULL);
    printf("%s\n", json);
    CHECK(unmarshal_struct_event3__from_json_str(&e3_out, json) == &e3_out);
    cJSON_free(json);
    CHECK(memcmp(&e3, &e3_out, sizeof(e3)) == 0);

    // Missing fields and wrong types are rejected.
    CHECK(unmarshal_struct_event__from_json_str(&e_out, "{\"pid\":1}") == NULL);
    CHECK(unmarshal_struct_event__from_json_str(&e_out, "not json") == NULL);
    CHECK(unmarshal_struct_event3__from_json_str(
              &e3_out, "{\"e2\":{\"unused_ptr\":1},\"g\":0}") == NULL);

    // struct S has padding, so compare the fields through a second marshal.
    struct S s, s_out;
    FILE *f = argc > 1 ? fopen(argv[1], "rb") : NULL;
    CHECK(f != NULL);
    CHECK(fread(&s, 1, sizeof(s), f) == sizeof(s));
    fclose(f);
    memset(&s_out, 0, sizeof(s_out));
    json = marshal_struct_S__to_json_str(&s);
    CHECK(json != NULL);
    printf("%s\n", json);
    CHECK(unmarshal_struct_S__from_json_str(&s_out, json) == &s_out);
    char *json2 = marshal_struct_S__to_json_str(&s_out);
    CHECK(json2 != NULL && strcmp(json, json2) == 0);
    cJSON_free(json);
    cJSON_free(json2);
    CHECK(s_out.arr1[1][2][3] == (1 << 16) + (2 << 8) + 3);
    CHECK(strcmp(s_out.str_arr[9], "hello 9") == 0);
    CHECK(s_out.ft == 1.23f && s_out.dbl == 4.56);
    CHECK(s_out.u64v == 0x123456789abcdef0ULL && s_out.i64v == -0x123456789abcdef0LL);
    CHECK(s_out.i8v == -0x12 && s_out.e == 2);
    return 0;
}
