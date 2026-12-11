interface Env {
  ASSETS: {
    fetch(request: Request): Promise<Response>;
  };
}

const UPSTREAM_MANIFEST_URL = 'https://releases.heav3ns.com/latest.json';
const MANIFEST_PATH = '/api/releases/heav3ns-code/latest.json';

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (url.pathname === MANIFEST_PATH && (request.method === 'GET' || request.method === 'HEAD')) {
      try {
        const upstream = await fetch(UPSTREAM_MANIFEST_URL, {
          headers: { Accept: 'application/json' },
        });
        if (!upstream.ok) {
          return Response.json(
            { error: 'upstream_error', status: upstream.status },
            { status: 502, headers: { 'Cache-Control': 'no-store' } },
          );
        }
        const body = request.method === 'HEAD' ? null : await upstream.text();
        return new Response(body, {
          status: 200,
          headers: {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'public, max-age=60, must-revalidate',
          },
        });
      } catch {
        return Response.json(
          { error: 'upstream_unreachable' },
          { status: 502, headers: { 'Cache-Control': 'no-store' } },
        );
      }
    }

    return env.ASSETS.fetch(request);
  },
};
