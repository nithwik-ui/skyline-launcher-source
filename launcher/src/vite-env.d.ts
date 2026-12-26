/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Public, compile-time HTTPS account origin. Never contains a server key. */
  readonly VITE_SKYLINE_API_URL?: string;
  /** Set only by the site's demo build (site/scripts/demo.mjs). */
  readonly DEMO_PICTURE_ORIGIN?: string;
  /** The site's demo: where the feed's pictures are (site/scripts/demo-feed.mjs). */
  readonly DEMO_FEED_ORIGIN?: string;
}
