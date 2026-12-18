import { useId, useRef, useState } from 'react';
import { ImagePlus, Trash2, UploadCloud } from 'lucide-react';

export default function ImageDropzone({
  label,
  helperText,
  file,
  onFileSelect,
  accept = 'image/*',
}) {
  const inputId = useId();
  const helpId = useId();
  const inputRef = useRef(null);
  const [dragOver, setDragOver] = useState(false);
  const [error, setError] = useState('');
  const [previewUrl, setPreviewUrl] = useState('');

  const handleSelected = (selectedFile) => {
    setError('');
    if (!selectedFile) return;

    const mime = String(selectedFile.type || '').toLowerCase();
    const ext = selectedFile.name?.split('.').pop()?.toLowerCase() || '';
    const validExt = ['jpg', 'jpeg', 'png', 'webp', 'heic', 'heif', 'avif', 'bmp', 'gif', 'tif', 'tiff'];
    if (!mime.startsWith('image/') && !validExt.includes(ext)) {
      setError('Unsupported file format. Please choose a valid image (JPEG, PNG, WebP, HEIC, AVIF, etc.).');
      return;
    }
    if (selectedFile.size > 10 * 1024 * 1024) {
      setError('Image exceeds 10 MB upload limit.');
      return;
    }

    if (previewUrl) URL.revokeObjectURL(previewUrl);
    setPreviewUrl(URL.createObjectURL(selectedFile));
    onFileSelect(selectedFile);
  };

  const handleClear = () => {
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    setPreviewUrl('');
    setError('');
    if (inputRef.current) inputRef.current.value = '';
    onFileSelect(null);
  };

  return (
    <div className="flex flex-col gap-2">
      <label htmlFor={inputId} className="text-sm font-semibold text-forest-900">
        {label}
      </label>

      <div
        onDragOver={(e) => {
          e.preventDefault();
          setDragOver(true);
        }}
        onDragLeave={() => setDragOver(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragOver(false);
          const dropped = e.dataTransfer.files?.[0];
          if (dropped) handleSelected(dropped);
        }}
        className={`relative rounded-2xl border-2 border-dashed p-5 transition-colors ${
          dragOver
            ? 'border-forest-600 bg-forest-50'
            : 'border-forest-200 bg-cream-50 hover:border-forest-500'
        }`}
      >
        <input
          ref={inputRef}
          id={inputId}
          type="file"
          accept={accept}
          aria-describedby={helpId}
          aria-invalid={error ? 'true' : undefined}
          onChange={(e) => handleSelected(e.target.files?.[0])}
          className="visually-hidden"
        />

        {!file ? (
          <div className="flex flex-col items-center justify-center gap-3 py-4 text-center">
            <div className="flex h-12 w-12 items-center justify-center rounded-full bg-forest-100 text-forest-800">
              <UploadCloud className="h-6 w-6" aria-hidden="true" />
            </div>
            <div>
              <p className="text-sm font-medium text-forest-900">
                Drag &amp; drop an image here, or browse from your device
              </p>
              <p id={helpId} className="mt-1 text-xs text-forest-700">
                {helperText} (JPEG, PNG, WebP, HEIC, AVIF up to 10 MB)
              </p>
            </div>
            <label
              htmlFor={inputId}
              className="inline-flex min-h-[48px] cursor-pointer items-center gap-2 rounded-xl bg-forest-800 px-4 py-2.5 text-sm font-semibold text-white shadow-sm transition hover:bg-forest-700"
            >
              <ImagePlus className="h-4 w-4" aria-hidden="true" />
              Choose Image
            </label>
          </div>
        ) : (
          <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex items-center gap-4">
              {previewUrl && (
                <img
                  src={previewUrl}
                  alt={`Preview of ${file.name}`}
                  width={88}
                  height={88}
                  className="h-20 w-20 rounded-xl border border-forest-200 object-cover"
                />
              )}
              <div className="min-w-0">
                <p className="truncate text-sm font-semibold text-forest-900">{file.name}</p>
                <p id={helpId} className="text-xs text-forest-700">
                  {(file.size / 1024).toFixed(1)} KB • Ready for agent preprocessing
                </p>
              </div>
            </div>
            <button
              type="button"
              onClick={handleClear}
              className="inline-flex min-h-[48px] items-center justify-center gap-2 rounded-xl border border-red-200 bg-white px-4 py-2 text-sm font-medium text-red-700 transition hover:bg-red-50"
            >
              <Trash2 className="h-4 w-4" aria-hidden="true" />
              Remove
            </button>
          </div>
        )}
      </div>

      {error && (
        <p role="alert" className="text-xs font-medium text-red-700">
          {error}
        </p>
      )}
    </div>
  );
}
