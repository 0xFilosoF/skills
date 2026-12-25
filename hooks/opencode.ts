// OpenCode v2 supplies the conversation. RYVZ supplies roles and selected bundles.
import { Plugin } from "@opencode/plugin"
import { spawnSync } from "node:child_process"

export default Plugin.define({
  id: "ryvz-on-demand",
  async setup(ctx) {
    await ctx.session.hook("context", (event) => {
      const result = spawnSync("ryvz", ["hook", "opencode"], {
        input: JSON.stringify({ hook_event_name: "UserPromptSubmit" }),
        timeout: 1500, encoding: "utf8", maxBuffer: 16384, shell: false
      })
      if (result.status !== 0) return
      try {
        const { context } = JSON.parse(result.stdout)
        if (typeof context === "string" && context.length <= 2048 &&
            !event.system.some(p => p.type === "text" && p.text === context)) {
          event.system.push({ type: "text", text: context })
        }
      } catch { /* Optional context. The host can continue without it. */ }
    })
  }
})
