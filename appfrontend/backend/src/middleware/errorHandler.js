export function notFoundHandler(req, res) {
  res.status(404).json({
    error: 'Endpoint not found',
    path: req.originalUrl,
  });
}

export function errorHandler(err, _req, res, _next) {
  const status = err.statusCode || (err.name === 'MulterError' ? 400 : 500);
  res.status(status).json({
    error: err.message || 'Internal server error',
    code: err.code || undefined,
  });
}
