import { AlertDialog } from "nsh/base";

export interface ConfirmOptions {
  title: string;
  description?: string;
  confirm: string;
  cancel: string;
  destructive?: boolean;
}

export async function confirmAction(options: ConfirmOptions): Promise<boolean> {
  const result = await AlertDialog.show({
    title: options.title,
    description: options.description ?? null,
    actions: [
      { id: "cancel", label: options.cancel, role: "cancel" },
      { id: "confirm", label: options.confirm, role: options.destructive === true ? "destructive" : "default" },
    ],
  });
  return result.action === "confirm";
}
