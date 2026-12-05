self.onmessage = async (event: MessageEvent<{ source: string; mode: string; input: string }>) => {
  try {
    const url = new URL(`${import.meta.env.BASE_URL}wasm/rodlang_browser.js`, self.location.origin)
      .href
    const runtime = await import(/* @vite-ignore */ url)
    await runtime.default()
    self.postMessage(JSON.parse(runtime.run(event.data.source, event.data.mode, event.data.input)))
  } catch (error) {
    self.postMessage({ ok: false, error: error instanceof Error ? error.message : String(error) })
  }
}
