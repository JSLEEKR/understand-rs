package server

import (
	"fmt"
	"net/http"
	"sync"
)

const DefaultPort = 8080

var (
	mu      sync.Mutex
	counter int
)

type Server struct {
	Port int
	Host string
}

type Handler interface {
	Handle(w http.ResponseWriter, r *http.Request)
	Name() string
}

type Middleware func(http.Handler) http.Handler

func NewServer(port int) *Server {
	return &Server{Port: port, Host: "localhost"}
}

func (s *Server) Start() error {
	addr := fmt.Sprintf("%s:%d", s.Host, s.Port)
	return http.ListenAndServe(addr, nil)
}

func (s *Server) Stop() {
	mu.Lock()
	defer mu.Unlock()
	counter++
}

func (s *Server) Address() string {
	return fmt.Sprintf("%s:%d", s.Host, s.Port)
}

func createHandler() Handler {
	return nil
}
