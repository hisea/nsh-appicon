// `nsh test` builds a headless runner with the module: the icon is faked, as a
// headless run has none.
import { expect, open, test } from "nsh/test";

test("sets the icon from an image's bytes, and a refusal reaches the app", async () => {
  const set: number[][] = [];
  const app = await open("./App.tsx", {
    modules: {
      "nsh-appicon": {
        "AppIcon.set": (image: Uint8Array) => {
          // A stand-in is given the bytes as a record of their places.
          const bytes = Object.values(image);
          if (bytes.length === 0) throw new Error("the icon is not an image");
          set.push(bytes);
        },
      },
    },
  });
  await app.press("Set icon");
  await app.waitFor("text:icon: set");
  expect(set).toEqual([[1, 2, 3]]);
  await app.press("Set nothing");
  await app.waitUntil(() => app.texts().some((text) => text.startsWith("refused:") && text.includes("the icon is not an image")));
  expect(set).toHaveLength(1);
});
