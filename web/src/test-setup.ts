import { afterAll } from "vitest";

// why: bits-ui body-scroll-lock resets document.body on a 24ms timer that fires after happy-dom teardown.
afterAll(async () => {
  await new Promise((resolve) => setTimeout(resolve, 30));
});
