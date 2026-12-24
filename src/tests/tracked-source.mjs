// Use the same declaration order as the editor build.
import {readFileSync} from "node:fs";

const read = file => readFileSync(new URL("../mod/tracked/" + file, import.meta.url), "utf8");
export const trackedSource = read("order.txt").trim().split(/\r?\n/)
    .map(name => read(name + ".galaxy")).join("");
