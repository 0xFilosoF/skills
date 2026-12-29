// The renderer is injected so callers can observe successes, failures and concurrency.
export function createExporter(render) {
  return async request => render(request)
}
