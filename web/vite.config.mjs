import { defineConfig } from 'vite';

const title = 'SighashLab | Bitcoin Protocol Workbench';
const description = 'Decode Bitcoin transactions and blocks, calculate signature hashes, verify supported spends, and build CPFP block templates.';
const repository = 'https://github.com/ahmershahdev/sighashlab';

function publicUrl() {
  const configured = process.env.SIGHASHLAB_PUBLIC_URL?.trim();
  if (!configured) return null;
  const url = new URL(configured);
  if (url.protocol !== 'https:' || url.username || url.password || url.search || url.hash || url.pathname !== '/') {
    throw new Error('SIGHASHLAB_PUBLIC_URL must be an HTTPS site origin, without credentials, a path, query, or fragment.');
  }
  return url;
}

const meta = (attr, id, content) => ({
  tag: 'meta',
  attrs: { [attr]: id, content },
  injectTo: 'head',
});

export default defineConfig(({ mode }) => ({
  build: { sourcemap: mode === 'coverage' ? 'inline' : false },
  plugins: [{
    name: 'sighashlab-metadata',
    transformIndexHtml() {
      const canonical = publicUrl();
      const schema = {
        '@context': 'https://schema.org',
        '@type': 'SoftwareApplication',
        name: 'SighashLab',
        description,
        applicationCategory: 'DeveloperApplication',
        operatingSystem: 'Windows, macOS, Linux',
        isAccessibleForFree: true,
        license: 'https://spdx.org/licenses/MIT.html',
        sameAs: repository,
        ...(canonical && { url: canonical.href, image: new URL('og-image.png', canonical).href }),
      };
      const tags = [
        meta('name', 'description', description),
        meta('name', 'robots', canonical ? 'index, follow' : 'noindex, nofollow'),
        meta('property', 'og:type', 'website'),
        meta('property', 'og:site_name', 'SighashLab'),
        meta('property', 'og:title', title),
        meta('property', 'og:description', description),
        meta('name', 'twitter:card', canonical ? 'summary_large_image' : 'summary'),
        meta('name', 'twitter:title', title),
        meta('name', 'twitter:description', description),
        {
          tag: 'script', attrs: { type: 'application/ld+json' },
          children: JSON.stringify(schema).replaceAll('<', '\\u003c'),
          injectTo: 'head',
        },
      ];
      if (canonical) {
        const image = new URL('og-image.png', canonical).href;
        tags.push(
          { tag: 'link', attrs: { rel: 'canonical', href: canonical.href }, injectTo: 'head' },
          meta('property', 'og:url', canonical.href),
          meta('property', 'og:image', image),
          meta('property', 'og:image:width', '1200'),
          meta('property', 'og:image:height', '630'),
          meta('property', 'og:image:alt', 'SighashLab Bitcoin protocol workbench'),
          meta('name', 'twitter:image', image),
          meta('name', 'twitter:image:alt', 'SighashLab Bitcoin protocol workbench'),
        );
      }
      return tags;
    },
  }],
}));
