import os
from typing import Optional, List, Dict
from pathlib import Path

MAX_RETRIES = 3
DEFAULT_PORT = 8080
_internal_counter = 0

class Config:
    """Configuration class."""

    def __init__(self, name: str, port: int = DEFAULT_PORT):
        self.name = name
        self.port = port
        self._debug = False

    def with_debug(self) -> 'Config':
        self._debug = True
        return self

    def validate(self) -> bool:
        return len(self.name) > 0 and self.port > 0

class Server(Config):
    """Server that extends Config."""

    def __init__(self, name: str, port: int = DEFAULT_PORT):
        super().__init__(name, port)
        self.running = False

    def start(self):
        self.running = True

    def stop(self):
        self.running = False

    def _cleanup(self):
        """Private cleanup method."""
        pass

@staticmethod
def create_server(name: str, port: int = DEFAULT_PORT) -> Server:
    return Server(name, port)

def _helper():
    """Private helper function."""
    return 42
