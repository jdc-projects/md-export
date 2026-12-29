// Runs a program and prints the most memory that it, or one that it waited for, had, in bytes: `<seconds at most> <program> [argument…]`.
// On Linux that is never less than what the one who starts it has, so this must stay small.
import { argv, exit, kill, pid } from "node:process";

const [limit, ...command] = argv.slice(2);
const child = Bun.spawn(command, {
  stdio: ["ignore", "ignore", "inherit"],
  timeout: Number(limit) * 1000,
});
await child.exited;
console.log(child.resourceUsage()?.maxRSS ?? 0);
if (child.signalCode) kill(pid, child.signalCode);
exit(child.exitCode ?? 1);
