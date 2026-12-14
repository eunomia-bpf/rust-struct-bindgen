package simpleprog

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"
)

// dumper_test.bin is the struct S written by simple_prog.c
func readDump(t *testing.T) []byte {
	b, err := os.ReadFile("../../../../rust-struct-bindgen-proc-macro/assets/dumper_test.bin")
	if err != nil {
		t.Fatal(err)
	}
	return b
}

func TestFromBytes(t *testing.T) {
	var s S
	if err := s.FromBytes(readDump(t)); err != nil {
		t.Fatal(err)
	}
	for i := 0; i < 2; i++ {
		for j := 0; j < 3; j++ {
			for k := 0; k < 4; k++ {
				if want := int32(i<<16 + j<<8 + k); s.Arr1[i][j][k] != want {
					t.Errorf("Arr1[%d][%d][%d] = %d, want %d", i, j, k, s.Arr1[i][j][k], want)
				}
			}
		}
	}
	if s.Str != "A-String" {
		t.Errorf("Str = %q", s.Str)
	}
	for i := 0; i < 10; i++ {
		if want := fmt.Sprintf("hello %d", i); s.StrArr[i] != want {
			t.Errorf("StrArr[%d] = %q", i, s.StrArr[i])
		}
	}
	if s.Ft != 1.23 || s.Dbl != 4.56 {
		t.Errorf("Ft, Dbl = %v, %v", s.Ft, s.Dbl)
	}
	if s.U8v != 0x12 || s.U16v != 0x1234 || s.U32v != 0x12345678 || s.U64v != 0x123456789abcdef0 {
		t.Errorf("unsigned = %x %x %x %x", s.U8v, s.U16v, s.U32v, s.U64v)
	}
	if s.I8v != -0x12 || s.I16v != -0x1234 || s.I32v != -0x12345678 || s.I64v != -0x123456789abcdef0 {
		t.Errorf("signed = %d %d %d %d", s.I8v, s.I16v, s.I32v, s.I64v)
	}
	if s.E != E_C {
		t.Errorf("E = %d", s.E)
	}
}

func TestRoundTrip(t *testing.T) {
	dump := readDump(t)
	var s S
	if err := s.FromBytes(dump); err != nil {
		t.Fatal(err)
	}
	// simple_prog.c zero-fills the padding, so the bytes must match exactly
	b, err := s.ToBytes()
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(b, dump) {
		t.Error("ToBytes does not reproduce dumper_test.bin")
	}
}

func TestErrors(t *testing.T) {
	var s S
	if err := s.FromBytes(make([]byte, 10)); err == nil {
		t.Error("short buffer accepted")
	}
	s.Str = strings.Repeat("x", 20) // char[20] holds 19 bytes and the NUL
	if _, err := s.ToBytes(); err == nil {
		t.Error("string longer than the char array accepted")
	}
	dump := readDump(t)
	for i := 96; i < 116; i++ { // fill str with no NUL terminator
		dump[i] = 'x'
	}
	if err := s.FromBytes(dump); err == nil {
		t.Error("char array without NUL accepted")
	}
}
