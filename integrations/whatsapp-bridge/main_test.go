package main

import (
	"net/http"
	"net/http/httptest"
	"testing"

	"go.mau.fi/whatsmeow/types"
)

func TestSign(t *testing.T) {
	// Same value as Homy's whatsapp::sign("s3cret", b"{\"a\":1}").
	got := sign("s3cret", []byte(`{"a":1}`))
	if got != "sha256=5910e62016ef5034272c926c27071992a465c2335cecf41851bda071577f4f6d" {
		t.Fatalf("bad signature %q", got)
	}
	if got != sign("s3cret", []byte(`{"a":1}`)) || got == sign("other", []byte(`{"a":1}`)) {
		t.Fatal("signature not stable or not keyed")
	}
}

func TestRecipient(t *testing.T) {
	j, err := recipient("+41 79 123 45 67")
	if err != nil || j.User != "41791234567" || j.Server != types.DefaultUserServer {
		t.Fatalf("got %v %v", j, err)
	}
	j, err = recipient("12345@lid")
	if err != nil || j.Server != types.HiddenUserServer {
		t.Fatalf("got %v %v", j, err)
	}
	if _, err := recipient("abc"); err == nil {
		t.Fatal("want an error")
	}
}

func TestAuth(t *testing.T) {
	b := &bridge{cfg: config{secret: "0123456789abcdef", data: t.TempDir()}, sessions: map[string]*session{}}
	h := b.routes()
	hid := "0192a4c6-0000-7000-8000-000000000001"
	for _, c := range []struct {
		auth string
		path string
		want int
	}{
		{"", "/sessions/" + hid, http.StatusUnauthorized},
		{"Bearer wrong", "/sessions/" + hid, http.StatusUnauthorized},
		{"Bearer 0123456789abcdef", "/sessions/nope", http.StatusBadRequest},
		{"Bearer 0123456789abcdef", "/sessions/" + hid, http.StatusOK},
	} {
		r := httptest.NewRequest(http.MethodGet, c.path, nil)
		if c.auth != "" {
			r.Header.Set("Authorization", c.auth)
		}
		w := httptest.NewRecorder()
		h.ServeHTTP(w, r)
		if w.Code != c.want {
			t.Errorf("%s %q: got %d, want %d", c.path, c.auth, w.Code, c.want)
		}
	}
}
