import type { ServerEvent } from '../types/game';

export class KetsunaWs {
  private ws: WebSocket | null = null;
  private token: string;
  private onEvent: (ev: ServerEvent) => void;
  private closedManually = false;

  constructor(token: string, onEvent: (ev: ServerEvent) => void) {
    this.token = token;
    this.onEvent = onEvent;
    this.connect();
  }

  private connect() {
    const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const url = `${proto}//${window.location.host}/ws?token=${encodeURIComponent(this.token)}`;
    this.ws = new WebSocket(url);

    this.ws.onmessage = (e) => {
      try {
        const parsed = JSON.parse(e.data) as ServerEvent;
        this.onEvent(parsed);
      } catch {
        // Ignore malformed frames
      }
    };

    this.ws.onclose = () => {
      if (!this.closedManually) {
        setTimeout(() => this.connect(), 2000);
      }
    };
  }

  send(payload: Record<string, unknown>) {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(payload));
    }
  }

  close() {
    this.closedManually = true;
    this.ws?.close();
  }
}
