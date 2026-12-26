import type { ExtensionContext } from 'vscode';
import { GraphfmtServer } from './server.ts';

let server: GraphfmtServer | undefined;

export async function activate(context: ExtensionContext): Promise<void> {
  server = new GraphfmtServer(context);
  context.subscriptions.push(server);
  await server.startWhenNeeded();
}

export async function deactivate(): Promise<void> {
  await server?.stop();
}
