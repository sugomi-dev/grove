import { ImageResponse } from "@vercel/og";

export function GET() {
  return new ImageResponse(<div>og</div>);
}
