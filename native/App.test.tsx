import { expect, open, test } from "nsh/test";

test("mounts EasyQuran TSX shell", async () => {
  const app = await open("./App.tsx");
  expect(app.texts().length).toBeGreaterThan(0);
});
