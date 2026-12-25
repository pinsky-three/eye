import { copyFile } from "node:fs/promises";

const output = "../target/eye-web/ui/";
await Promise.all([
  copyFile("index.html", output + "index.html"),
  copyFile("viewer.js", output + "viewer.js"),
  copyFile("../assets/fonts/Inter-Regular.ttf", output + "inter.ttf"),
]);
