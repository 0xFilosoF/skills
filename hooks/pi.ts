import type { ExtensionAPI } from "@earendil-works/pi-coding-agent"
import { spawnSync } from "node:child_process"

export default function ryvz(pi: ExtensionAPI) {
  pi.on("before_agent_start", async (event, ctx) => {
    const out = spawnSync("ryvz", ["hook", "pi"], {
      cwd: ctx.cwd, input: JSON.stringify({hook_event_name:"UserPromptSubmit"}),
      timeout: 1500, maxBuffer: 16384, encoding: "utf8", shell: false
    })
    if (out.status !== 0) return
    try {
      const { context } = JSON.parse(out.stdout)
      if (typeof context === "string" && context.length <= 2048 &&
          !event.systemPrompt.includes(context)) {
        return { systemPrompt: event.systemPrompt + "\n\n" + context }
      }
    } catch { /* RYVZ is optional. */ }
  })
}
