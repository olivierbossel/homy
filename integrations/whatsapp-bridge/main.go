// Command whatsapp-bridge links spare WhatsApp numbers to Homy households as linked devices
// (like WhatsApp Web), forwards their one-to-one messages to Homy and sends Homy's replies.
//
// Environment:
//
//	HOMY_URL                where Homy listens, e.g. http://homy:8787
//	HOMY_WA_BRIDGE_SECRET   shared with Homy: bearer for this API, HMAC key for forwarded messages
//	BRIDGE_ADDR             listen address (default :8080)
//	BRIDGE_DATA             one SQLite file per household (default ./data)
package main

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"regexp"
	"strings"
	"sync"
	"syscall"
	"time"

	_ "github.com/mattn/go-sqlite3"
	"go.mau.fi/whatsmeow"
	"go.mau.fi/whatsmeow/proto/waE2E"
	"go.mau.fi/whatsmeow/store/sqlstore"
	"go.mau.fi/whatsmeow/types"
	"go.mau.fi/whatsmeow/types/events"
	waLog "go.mau.fi/whatsmeow/util/log"
	"google.golang.org/protobuf/proto"
)

// Largest file forwarded to Homy; bigger ones get a short reply instead.
const maxMedia = 40 << 20

var householdID = regexp.MustCompile(`^[0-9a-fA-F-]{36}$`)

type config struct {
	homyURL string
	secret  string
	data    string
}

// session is one household's linked device.
type session struct {
	mu        sync.Mutex
	household string
	client    *whatsmeow.Client
	container *sqlstore.Container
	state     string // none, pairing, connected, logged_out
	qr        string
	code      string
	lastError string
}

type bridge struct {
	cfg      config
	log      *slog.Logger
	http     *http.Client
	mu       sync.Mutex
	sessions map[string]*session
}

// Status is what GET /sessions/{household} answers.
type Status struct {
	State string `json:"state"`
	QR    string `json:"qr,omitempty"`
	Code  string `json:"code,omitempty"`
	// The linked number, digits only.
	Number string `json:"number,omitempty"`
	// The WhatsApp profile name of the linked number.
	Name  string `json:"name,omitempty"`
	Error string `json:"error,omitempty"`
}

// Inbound is one message forwarded to Homy.
type Inbound struct {
	From    string `json:"from"`
	Name    string `json:"name"`
	Text    string `json:"text,omitempty"`
	File    *File  `json:"file,omitempty"`
	Caption string `json:"caption,omitempty"`
}

type File struct {
	Filename string `json:"filename"`
	Mime     string `json:"mime"`
	Data     string `json:"data"` // base64
	Voice    bool   `json:"voice,omitempty"`
}

func main() {
	if len(os.Args) > 1 && os.Args[1] == "-health" {
		os.Exit(health())
	}
	log := slog.New(slog.NewTextHandler(os.Stderr, nil))
	cfg := config{
		homyURL: strings.TrimRight(os.Getenv("HOMY_URL"), "/"),
		secret:  os.Getenv("HOMY_WA_BRIDGE_SECRET"),
		data:    env("BRIDGE_DATA", "data"),
	}
	if cfg.homyURL == "" || len(cfg.secret) < 16 {
		log.Error("set HOMY_URL and HOMY_WA_BRIDGE_SECRET (16 characters or more)")
		os.Exit(2)
	}
	if err := os.MkdirAll(cfg.data, 0o700); err != nil {
		log.Error("data dir", "err", err)
		os.Exit(1)
	}
	b := &bridge{cfg: cfg, log: log, http: &http.Client{Timeout: 2 * time.Minute}, sessions: map[string]*session{}}
	b.restore()

	srv := &http.Server{Addr: env("BRIDGE_ADDR", ":8080"), Handler: b.routes(), ReadHeaderTimeout: 10 * time.Second}
	go func() {
		log.Info("listening", "addr", srv.Addr)
		if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			log.Error("listen", "err", err)
			os.Exit(1)
		}
	}()
	stop := make(chan os.Signal, 1)
	signal.Notify(stop, syscall.SIGINT, syscall.SIGTERM)
	<-stop
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	_ = srv.Shutdown(ctx)
	b.mu.Lock()
	for _, s := range b.sessions {
		if s.client != nil {
			s.client.Disconnect()
		}
	}
	b.mu.Unlock()
}

// health is the container check: 0 when the API answers.
func health() int {
	addr := env("BRIDGE_ADDR", ":8080")
	if strings.HasPrefix(addr, ":") {
		addr = "127.0.0.1" + addr
	}
	resp, err := (&http.Client{Timeout: 2 * time.Second}).Get("http://" + addr + "/health")
	if err != nil {
		return 1
	}
	_ = resp.Body.Close()
	if resp.StatusCode >= 300 {
		return 1
	}
	return 0
}

func env(k, def string) string {
	if v := os.Getenv(k); v != "" {
		return v
	}
	return def
}

// restore reconnects every household that was linked before a restart.
func (b *bridge) restore() {
	files, _ := filepath.Glob(filepath.Join(b.cfg.data, "*.db"))
	for _, f := range files {
		hid := strings.TrimSuffix(filepath.Base(f), ".db")
		if !householdID.MatchString(hid) {
			continue
		}
		s, err := b.open(hid)
		if err != nil {
			b.log.Warn("restore", "household", hid, "err", err)
			continue
		}
		if s.client.Store.ID == nil {
			continue
		}
		if err := s.client.Connect(); err != nil {
			b.log.Warn("reconnect", "household", hid, "err", err)
		}
	}
}

// open loads (or creates) the household's device store and client.
func (b *bridge) open(hid string) (*session, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	if s, ok := b.sessions[hid]; ok {
		return s, nil
	}
	ctx := context.Background()
	path := filepath.Join(b.cfg.data, hid+".db")
	container, err := sqlstore.New(ctx, "sqlite3", "file:"+path+"?_foreign_keys=on&_busy_timeout=5000", waLog.Noop)
	if err != nil {
		return nil, err
	}
	device, err := container.GetFirstDevice(ctx)
	if err != nil {
		return nil, err
	}
	s := &session{household: hid, container: container, state: "none"}
	s.client = whatsmeow.NewClient(device, waLog.Noop)
	if device.ID != nil {
		s.state = "connecting"
	}
	s.client.AddEventHandler(func(evt any) { b.event(s, evt) })
	b.sessions[hid] = s
	return s, nil
}

func (b *bridge) event(s *session, evt any) {
	switch v := evt.(type) {
	case *events.Connected, *events.PairSuccess:
		s.mu.Lock()
		s.state, s.qr, s.code, s.lastError = "connected", "", "", ""
		s.mu.Unlock()
		b.log.Info("connected", "household", s.household)
	case *events.LoggedOut:
		b.log.Info("logged out", "household", s.household, "reason", v.Reason.String())
		b.forget(s, "logged_out")
	case *events.Message:
		go b.forward(s, v)
	}
}

// forget drops the household's device after a logout.
func (b *bridge) forget(s *session, state string) {
	b.mu.Lock()
	delete(b.sessions, s.household)
	b.mu.Unlock()
	s.client.Disconnect()
	_ = s.container.Close()
	path := filepath.Join(b.cfg.data, s.household+".db")
	for _, p := range []string{path, path + "-wal", path + "-shm"} {
		_ = os.Remove(p)
	}
	s.mu.Lock()
	s.state = state
	s.mu.Unlock()
	if state == "logged_out" {
		// Keep the state visible to Homy until it asks again.
		b.mu.Lock()
		if _, ok := b.sessions[s.household]; !ok {
			b.sessions[s.household] = &session{household: s.household, state: state}
		}
		b.mu.Unlock()
	}
}

func (s *session) status() Status {
	s.mu.Lock()
	defer s.mu.Unlock()
	st := Status{State: s.state, QR: s.qr, Code: s.code, Error: s.lastError}
	if s.client != nil && s.client.Store.ID != nil {
		st.Number = s.client.Store.ID.User
		st.Name = s.client.Store.PushName
		if !s.client.IsConnected() && st.State == "connected" {
			st.State = "connecting"
		}
	}
	return st
}

// pair starts linking: QR codes are refreshed in the session; with a phone number a pairing
// code is asked for once the first QR code arrived (WhatsApp needs that order).
func (b *bridge) pair(hid, phone string) (Status, error) {
	b.mu.Lock()
	if s, ok := b.sessions[hid]; ok && s.client == nil {
		delete(b.sessions, hid) // a logged-out placeholder
	}
	b.mu.Unlock()
	s, err := b.open(hid)
	if err != nil {
		return Status{}, err
	}
	if s.client.Store.ID != nil {
		if !s.client.IsConnected() {
			_ = s.client.Connect()
		}
		return s.status(), nil
	}
	s.mu.Lock()
	pairing := s.state == "pairing" && s.client.IsConnected()
	s.mu.Unlock()
	if !pairing {
		qrs, err := s.client.GetQRChannel(context.Background())
		if err != nil {
			return Status{}, err
		}
		if err := s.client.Connect(); err != nil {
			return Status{}, err
		}
		s.mu.Lock()
		s.state, s.qr, s.code, s.lastError = "pairing", "", "", ""
		s.mu.Unlock()
		first := make(chan struct{})
		go func() {
			once := sync.Once{}
			for item := range qrs {
				s.mu.Lock()
				switch item.Event {
				case "code":
					s.qr = item.Code
				case "success":
					s.qr = ""
				case "timeout":
					s.state, s.qr = "none", ""
					s.lastError = "timeout"
				default:
					s.state, s.qr = "none", ""
					s.lastError = item.Event
				}
				s.mu.Unlock()
				once.Do(func() { close(first) })
			}
			once.Do(func() { close(first) })
		}()
		select {
		case <-first:
		case <-time.After(15 * time.Second):
		}
	}
	if digits := onlyDigits(phone); digits != "" {
		code, err := s.client.PairPhone(context.Background(), digits, true, whatsmeow.PairClientChrome, "Chrome (Linux)")
		if err != nil {
			s.mu.Lock()
			s.lastError = err.Error()
			s.mu.Unlock()
		} else {
			s.mu.Lock()
			s.code = code
			s.mu.Unlock()
		}
	}
	return s.status(), nil
}

func onlyDigits(s string) string {
	var out strings.Builder
	for _, r := range s {
		if r >= '0' && r <= '9' {
			out.WriteRune(r)
		}
	}
	return out.String()
}

// sender is how Homy knows the chat: the phone number when WhatsApp gives it, else the full JID.
func (b *bridge) sender(s *session, chat types.JID) string {
	if chat.Server == types.DefaultUserServer {
		return chat.User
	}
	if chat.Server == types.HiddenUserServer {
		if pn, err := s.client.Store.LIDs.GetPNForLID(context.Background(), chat); err == nil && !pn.IsEmpty() {
			return pn.User
		}
	}
	return chat.String()
}

// recipient turns what Homy sends to back into a JID.
func recipient(to string) (types.JID, error) {
	if strings.Contains(to, "@") {
		return types.ParseJID(to)
	}
	digits := onlyDigits(to)
	if digits == "" {
		return types.JID{}, fmt.Errorf("bad recipient")
	}
	return types.NewJID(digits, types.DefaultUserServer), nil
}

func (b *bridge) forward(s *session, m *events.Message) {
	info := m.Info
	if info.IsFromMe || info.IsGroup || info.Chat.Server == types.BroadcastServer || info.Chat.Server == types.NewsletterServer {
		return
	}
	ctx := context.Background()
	in := Inbound{From: b.sender(s, info.Chat), Name: info.PushName}
	msg := m.Message
	if msg == nil {
		return
	}
	if inner := msg.GetEphemeralMessage().GetMessage(); inner != nil {
		msg = inner
	}
	if inner := msg.GetViewOnceMessage().GetMessage(); inner != nil {
		msg = inner
	}
	var media whatsmeow.DownloadableMessage
	switch {
	case msg.GetConversation() != "":
		in.Text = msg.GetConversation()
	case msg.GetExtendedTextMessage() != nil:
		in.Text = msg.GetExtendedTextMessage().GetText()
	case msg.GetImageMessage() != nil:
		img := msg.GetImageMessage()
		media, in.Caption = img, img.GetCaption()
		in.File = &File{Mime: img.GetMimetype(), Filename: "whatsapp" + ext(img.GetMimetype(), ".jpg")}
		if img.GetFileLength() > maxMedia {
			media = nil
		}
	case msg.GetDocumentMessage() != nil:
		doc := msg.GetDocumentMessage()
		media, in.Caption = doc, doc.GetCaption()
		name := doc.GetFileName()
		if name == "" {
			name = "whatsapp" + ext(doc.GetMimetype(), ".pdf")
		}
		in.File = &File{Mime: doc.GetMimetype(), Filename: name}
		if doc.GetFileLength() > maxMedia {
			media = nil
		}
	case msg.GetAudioMessage().GetPTT():
		audio := msg.GetAudioMessage()
		media = audio
		in.File = &File{Mime: audio.GetMimetype(), Filename: "voice.ogg", Voice: true}
		if audio.GetFileLength() > maxMedia {
			media = nil
		}
	default:
		// Stickers, music, reactions…: Homy answers with what it understands.
	}
	if in.File != nil {
		if media == nil {
			in.File, in.Text = nil, ""
		} else {
			data, err := s.client.Download(ctx, media)
			if err != nil {
				b.log.Warn("download", "household", s.household, "err", err)
				return
			}
			in.File.Data = base64.StdEncoding.EncodeToString(data)
		}
	}
	_ = s.client.MarkRead(ctx, []types.MessageID{info.ID}, time.Now(), info.Chat, info.Sender)
	_ = s.client.SendChatPresence(ctx, info.Chat, types.ChatPresenceComposing, types.ChatPresenceMediaText)
	defer func() { _ = s.client.SendChatPresence(ctx, info.Chat, types.ChatPresencePaused, types.ChatPresenceMediaText) }()
	body, _ := json.Marshal(in)
	req, _ := http.NewRequest(http.MethodPost, fmt.Sprintf("%s/api/channels/whatsapp/%s/bridge", b.cfg.homyURL, s.household), bytes.NewReader(body))
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("X-Homy-Signature", sign(b.cfg.secret, body))
	resp, err := b.http.Do(req)
	if err != nil {
		b.log.Warn("forward", "household", s.household, "err", err)
		return
	}
	_ = resp.Body.Close()
	if resp.StatusCode >= 300 {
		b.log.Warn("forward", "household", s.household, "status", resp.StatusCode)
	}
}

func ext(mime, def string) string {
	switch mime {
	case "image/png":
		return ".png"
	case "image/jpeg":
		return ".jpg"
	case "image/webp":
		return ".webp"
	case "application/pdf":
		return ".pdf"
	}
	return def
}

func sign(secret string, body []byte) string {
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write(body)
	return "sha256=" + hex.EncodeToString(mac.Sum(nil))
}

// ---------------------------------------------------------------- HTTP API

func (b *bridge) routes() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /health", func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(http.StatusNoContent) })
	mux.HandleFunc("GET /sessions/{household}", b.auth(func(w http.ResponseWriter, r *http.Request, hid string) {
		b.mu.Lock()
		s, ok := b.sessions[hid]
		b.mu.Unlock()
		if !ok {
			if _, err := os.Stat(filepath.Join(b.cfg.data, hid+".db")); err != nil {
				reply(w, http.StatusOK, Status{State: "none"})
				return
			}
			var err error
			if s, err = b.open(hid); err != nil {
				fail(w, err)
				return
			}
		}
		reply(w, http.StatusOK, s.status())
	}))
	mux.HandleFunc("POST /sessions/{household}", b.auth(func(w http.ResponseWriter, r *http.Request, hid string) {
		var in struct {
			Phone string `json:"phone"`
		}
		_ = json.NewDecoder(limited(w, r)).Decode(&in)
		st, err := b.pair(hid, in.Phone)
		if err != nil {
			fail(w, err)
			return
		}
		reply(w, http.StatusOK, st)
	}))
	mux.HandleFunc("DELETE /sessions/{household}", b.auth(func(w http.ResponseWriter, r *http.Request, hid string) {
		b.mu.Lock()
		s, ok := b.sessions[hid]
		b.mu.Unlock()
		if ok && s.client != nil {
			if s.client.Store.ID != nil && s.client.IsConnected() {
				_ = s.client.Logout(r.Context())
			}
			b.forget(s, "none")
		}
		b.mu.Lock()
		delete(b.sessions, hid)
		b.mu.Unlock()
		path := filepath.Join(b.cfg.data, hid+".db")
		for _, p := range []string{path, path + "-wal", path + "-shm"} {
			_ = os.Remove(p)
		}
		w.WriteHeader(http.StatusNoContent)
	}))
	mux.HandleFunc("POST /sessions/{household}/send", b.auth(func(w http.ResponseWriter, r *http.Request, hid string) {
		var in struct {
			To   string `json:"to"`
			Text string `json:"text"`
		}
		if err := json.NewDecoder(limited(w, r)).Decode(&in); err != nil || in.Text == "" {
			reply(w, http.StatusBadRequest, map[string]string{"error": "to and text are required"})
			return
		}
		b.mu.Lock()
		s, ok := b.sessions[hid]
		b.mu.Unlock()
		if !ok || s.client == nil || s.client.Store.ID == nil {
			reply(w, http.StatusConflict, map[string]string{"error": "no WhatsApp linked for this household"})
			return
		}
		to, err := recipient(in.To)
		if err != nil {
			reply(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		if _, err := s.client.SendMessage(r.Context(), to, &waE2E.Message{Conversation: proto.String(in.Text)}); err != nil {
			fail(w, err)
			return
		}
		w.WriteHeader(http.StatusNoContent)
	}))
	return mux
}

func limited(w http.ResponseWriter, r *http.Request) io.ReadCloser {
	return http.MaxBytesReader(w, r.Body, 1<<20)
}

func (b *bridge) auth(next func(http.ResponseWriter, *http.Request, string)) http.HandlerFunc {
	want := []byte("Bearer " + b.cfg.secret)
	return func(w http.ResponseWriter, r *http.Request) {
		if subtle.ConstantTimeCompare([]byte(r.Header.Get("Authorization")), want) != 1 {
			reply(w, http.StatusUnauthorized, map[string]string{"error": "unauthorized"})
			return
		}
		hid := r.PathValue("household")
		if !householdID.MatchString(hid) {
			reply(w, http.StatusBadRequest, map[string]string{"error": "bad household id"})
			return
		}
		next(w, r, strings.ToLower(hid))
	}
}

func reply(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

func fail(w http.ResponseWriter, err error) {
	reply(w, http.StatusBadGateway, map[string]string{"error": err.Error()})
}
