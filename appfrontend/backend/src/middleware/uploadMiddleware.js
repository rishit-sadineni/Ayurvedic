import path from 'node:path';
import multer from 'multer';

const maxMb = Number(process.env.MAX_UPLOAD_MB || 10);

const ALLOWED_IMAGE_MIME = new Set([
  'image/jpeg',
  'image/jpg',
  'image/pjpeg',
  'image/png',
  'image/webp',
  'image/heic',
  'image/heif',
  'image/heic-sequence',
  'image/heif-sequence',
  'image/avif',
  'image/bmp',
  'image/x-ms-bmp',
  'image/gif',
  'image/tiff',
]);

const ALLOWED_IMAGE_EXT = new Set([
  '.jpg',
  '.jpeg',
  '.png',
  '.webp',
  '.heic',
  '.heif',
  '.avif',
  '.bmp',
  '.gif',
  '.tif',
  '.tiff',
]);

export function isAllowedImageUpload(file) {
  if (!file) return false;
  const mime = String(file.mimetype || '').toLowerCase().split(';')[0].trim();
  if (ALLOWED_IMAGE_MIME.has(mime) || mime.startsWith('image/')) {
    return true;
  }
  const ext = path.extname(String(file.originalname || '')).toLowerCase();
  return (mime === '' || mime === 'application/octet-stream') && ALLOWED_IMAGE_EXT.has(ext);
}

const storage = multer.memoryStorage();

function fileFilter(_req, file, cb) {
  if (isAllowedImageUpload(file)) {
    cb(null, true);
  } else {
    const err = new Error(
      'Unsupported file format. Please upload a JPEG, PNG, WebP, HEIC/HEIF, AVIF, BMP, GIF, or TIFF image.'
    );
    err.statusCode = 400;
    cb(err, false);
  }
}

export const upload = multer({
  storage,
  limits: { fileSize: maxMb * 1024 * 1024 },
  fileFilter,
});
