package nested

import (
	"encoding/binary"
	"reflect"
	"testing"
)

func TestLayout(t *testing.T) {
	in := outer{
		One:   inner{Id: 1, Name: "one"},
		Many:  [2]inner{{Id: 2, Name: "two"}, {Id: 3, Name: "three"}},
		Ptr:   0xdeadbeef,
		Flag:  true,
		Small: -2,
		Big:   -3,
	}
	b, err := in.ToBytes()
	if err != nil {
		t.Fatal(err)
	}
	// Offsets of struct outer in nested.c on a 64-bit target
	le := binary.LittleEndian
	if le.Uint32(b[0:]) != 1 || string(b[4:7]) != "one" || b[7] != 0 {
		t.Error("one")
	}
	if le.Uint32(b[12:]) != 2 || le.Uint32(b[24:]) != 3 || string(b[28:33]) != "three" {
		t.Error("many")
	}
	if le.Uint64(b[40:]) != 0xdeadbeef || b[48] != 1 || int8(b[49]) != -2 || int64(le.Uint64(b[56:])) != -3 {
		t.Error("scalars")
	}
	var out outer
	if err := out.FromBytes(b); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(in, out) {
		t.Errorf("round trip: got %+v, want %+v", out, in)
	}
}
