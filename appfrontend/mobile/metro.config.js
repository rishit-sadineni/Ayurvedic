const http = require('http');
const { getDefaultConfig } = require('expo/metro-config');

const config = getDefaultConfig(__dirname);

config.server = {
  ...config.server,
  enhanceMiddleware: (middleware) => (req, res, next) => {
    // Proxy /api/* requests from Expo Go over the existing port-8081 tunnel to Rust Axum backend (port 8000)
    if (req.url && req.url.startsWith('/api')) {
      const headers = { ...req.headers, host: '127.0.0.1:8000' };
      const proxyReq = http.request(
        {
          hostname: '127.0.0.1',
          port: 8000,
          path: req.url,
          method: req.method,
          headers,
        },
        (proxyRes) => {
          res.writeHead(proxyRes.statusCode || 502, proxyRes.headers);
          proxyRes.pipe(res, { end: true });
        }
      );
      proxyReq.on('error', (err) => {
        res.writeHead(502, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({ error: `Backend proxy error: ${err.message}` }));
      });
      req.pipe(proxyReq, { end: true });
      return;
    }

    const proto = req.headers['x-forwarded-proto'];
    if (Array.isArray(proto)) {
      req.headers['x-forwarded-proto'] = proto[proto.length - 1].trim();
    } else if (typeof proto === 'string' && proto.includes(',')) {
      const parts = proto.split(',').map((s) => s.trim()).filter(Boolean);
      req.headers['x-forwarded-proto'] = parts.includes('https') ? 'https' : parts[0];
    }

    const host = req.headers['x-forwarded-host'];
    if (Array.isArray(host)) {
      req.headers['x-forwarded-host'] = host[0].trim();
    } else if (typeof host === 'string' && host.includes(',')) {
      req.headers['x-forwarded-host'] = host.split(',')[0].trim();
    }

    return middleware(req, res, next);
  },
};

module.exports = config;
