/** Normalize palette and grayscale PNGs to the static RGBA format used by the client. */
export async function normalizeSkinPng(file: File): Promise<string> {
  if (file.size > 65536) throw new Error('Choose a PNG skin under 64 KB.');
  const bytes = new Uint8Array(await file.arrayBuffer());
  const signature = [137, 80, 78, 71, 13, 10, 26, 10];
  if (bytes.length < 33 || signature.some((value, index) => bytes[index] !== value)) {
    throw new Error('Choose a valid PNG skin.');
  }
  const header = new DataView(bytes.buffer);
  const width = header.getUint32(16),
    height = header.getUint32(20);
  if (width !== 64 || (height !== 32 && height !== 64)) {
    throw new Error('Skin dimensions must be 64×64 or 64×32 pixels.');
  }
  const image = await createImageBitmap(file);
  try {
    if (image.width !== width || image.height !== height)
      throw new Error('Invalid PNG dimensions.');
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext('2d');
    if (!context) throw new Error('Cannot prepare this skin preview.');
    context.drawImage(image, 0, 0);
    return canvas.toDataURL('image/png').split(',')[1] ?? '';
  } finally {
    image.close();
  }
}
