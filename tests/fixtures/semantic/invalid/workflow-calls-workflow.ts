// Um Workflow não chama outro na v1.
async function filho(): Promise<void> {
  "use workflow";
}

export async function pai(): Promise<void> {
  "use workflow";
  await filho();
}
