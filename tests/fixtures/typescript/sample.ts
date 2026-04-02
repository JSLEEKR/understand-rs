import { EventEmitter } from 'events';
import * as fs from 'fs';

export interface Config {
    name: string;
    debug: boolean;
    port: number;
}

export type Result<T> = { ok: true; value: T } | { ok: false; error: Error };

export enum LogLevel {
    Debug = 'debug',
    Info = 'info',
    Warn = 'warn',
    Error = 'error',
}

export class Server extends EventEmitter {
    private port: number;
    private host: string;

    constructor(config: Config) {
        super();
        this.port = config.port;
        this.host = 'localhost';
    }

    start(): void {
        this.emit('start');
    }

    stop(): void {
        this.emit('stop');
    }

    address(): string {
        return `${this.host}:${this.port}`;
    }
}

export const DEFAULT_PORT = 8080;
export const VERSION = '1.0.0';

const internal_state: Map<string, unknown> = new Map();

export function createServer(config: Config): Server {
    return new Server(config);
}

export const shutdown = (server: Server): void => {
    server.stop();
};
