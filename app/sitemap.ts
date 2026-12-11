import type { MetadataRoute } from 'next';

export const dynamic = 'force-static';

export default function sitemap(): MetadataRoute.Sitemap {
  return [
    {
      url: 'https://meowacc.com',
      lastModified: new Date('2026-12-11'),
      changeFrequency: 'weekly',
      priority: 1,
    },
    {
      url: 'https://meowacc.com/code',
      lastModified: new Date('2026-12-11'),
      changeFrequency: 'weekly',
      priority: 0.9,
    },
  ];
}
