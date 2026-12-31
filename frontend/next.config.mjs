// [LAYER: UI]
/** Pure static export. No server, no database. */
const nextConfig = {
  output: 'export',
  reactStrictMode: true,
  devIndicators: false,
  poweredByHeader: false,
  trailingSlash: false,
  images: { unoptimized: true },
};
export default nextConfig;
