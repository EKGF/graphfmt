import { commands, type ExtensionContext } from 'vscode';
import { DocumentConverter } from './converter.ts';
import { GraphfmtServer } from './server.ts';

let server: GraphfmtServer | undefined;

export async function activate(context: ExtensionContext): Promise<void> {
  server = new GraphfmtServer(context);
  const converter = new DocumentConverter(server);
  context.subscriptions.push(
    server,
    commands.registerCommand('graphfmt.convertTo', (file, format) => converter.run(file, format)),
  );
  await server.startWhenNeeded();
}

export async function deactivate(): Promise<void> {
  await server?.stop();
}
