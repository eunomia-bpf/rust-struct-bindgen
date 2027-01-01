typedef unsigned int u32;
typedef _Bool bool;

struct inner {
    u32 id;
    char name[8];
};

struct outer {
    struct inner one;
    struct inner many[2];
    void *ptr;
    bool flag;
    signed char small;
    long long big;
};

struct outer *__dummy;
