import type { LiquidationCluster } from '../lib/portfolio';
import { fmtPriceShort } from '../lib/portfolio';

interface LiquidationHeatmapProps {
  clusters: LiquidationCluster[];
  markPx?: number;
  userLiqPx?: number;
}

// ── SVG Constants ───────────────────────────────────────────────────────────

const SVG_W       = 240;
const SVG_H       = 280;
const PAD_LEFT    = 62;   // space for price labels
const PAD_RIGHT   = 80;   // space for cluster info
const PAD_TOP     = 16;
const PAD_BOTTOM  = 16;
const CHART_W     = SVG_W - PAD_LEFT - PAD_RIGHT;
const CHART_H     = SVG_H - PAD_TOP - PAD_BOTTOM;
const MIN_BAND_H  = 8;

// ── Color interpolation: accent → danger based on concentration ─────────────

function bandColor(notionalPct: number): string {
  // 0% → accent (#F7A825), 50%+ → danger (#F43F5E)
  const t = Math.min(notionalPct / 0.5, 1);
  const r = Math.round(0xF7 + (0xF4 - 0xF7) * t);
  const g = Math.round(0xA8 + (0x3F - 0xA8) * t);
  const b = Math.round(0x25 + (0x5E - 0x25) * t);
  return `rgb(${r}, ${g}, ${b})`;
}

function bandOpacity(notionalPct: number): number {
  // Higher concentration → higher opacity (0.3 to 0.9)
  return 0.3 + Math.min(notionalPct / 0.5, 1) * 0.6;
}

// ── Component ────────────────────────────────────────────────────────────────

export function LiquidationHeatmap({ clusters, markPx, userLiqPx }: LiquidationHeatmapProps) {
  if (clusters.length < 2) return null;

  // Compute price domain
  const allPrices = clusters.flatMap(c => [c.minLiqPx, c.maxLiqPx]);
  if (markPx !== undefined) allPrices.push(markPx);
  if (userLiqPx !== undefined) allPrices.push(userLiqPx);

  const minPrice = Math.min(...allPrices);
  const maxPrice = Math.max(...allPrices);
  const pricePad = (maxPrice - minPrice) * 0.1;
  const domainMin = minPrice - pricePad;
  const domainMax = maxPrice + pricePad;
  const domainRange = domainMax - domainMin;

  // Y scale: top = high price, bottom = low price
  function priceToY(px: number): number {
    return PAD_TOP + (1 - (px - domainMin) / domainRange) * CHART_H;
  }

  // Band thickness based on sqrt(grossNotional), normalized
  const sqrtNotionals = clusters.map(c => Math.sqrt(c.grossNotional));
  const maxSqrt       = Math.max(...sqrtNotionals);

  return (
    <div className="w-full">
      <svg
        viewBox={`0 0 ${SVG_W} ${SVG_H}`}
        className="w-full"
        preserveAspectRatio="xMidYMid meet"
        role="img"
        aria-label="Liquidation cluster heatmap"
      >
        {/* Diagonal stripe pattern for high concentration */}
        <defs>
          <pattern id="hc-stripes" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <line x1="0" y1="0" x2="0" y2="6" stroke="rgba(244,63,94,0.3)" strokeWidth="2" />
          </pattern>
        </defs>

        {/* Chart background */}
        <rect
          x={PAD_LEFT}
          y={PAD_TOP}
          width={CHART_W}
          height={CHART_H}
          fill="#12131A"
          rx="4"
        />

        {/* Cluster bands */}
        {clusters.map((cluster, i) => {
          const yTop    = priceToY(cluster.maxLiqPx);
          const yBottom = priceToY(cluster.minLiqPx);
          const rawH    = yBottom - yTop;
          const bandH   = Math.max(rawH, MIN_BAND_H);
          const yAdj    = rawH < MIN_BAND_H ? yTop - (MIN_BAND_H - rawH) / 2 : yTop;

          // Width based on sqrt normalization
          const widthFrac = maxSqrt > 0 ? sqrtNotionals[i] / maxSqrt : 1;
          const bandW     = CHART_W * 0.3 + CHART_W * 0.7 * widthFrac;
          const bandX     = PAD_LEFT + (CHART_W - bandW) / 2;

          const color   = bandColor(cluster.notionalPct);
          const opacity = bandOpacity(cluster.notionalPct);

          return (
            <g key={i}>
              {/* Main band */}
              <rect
                x={bandX}
                y={yAdj}
                width={bandW}
                height={bandH}
                rx="3"
                fill={color}
                fillOpacity={opacity}
                aria-label={`Cluster: ${cluster.count} positions, ${(cluster.notionalPct * 100).toFixed(0)}% concentration at ~${fmtPriceShort(cluster.anchorPx)}`}
              />
              {/* High concentration stripe overlay */}
              {cluster.highConcentration && (
                <rect
                  x={bandX}
                  y={yAdj}
                  width={bandW}
                  height={bandH}
                  rx="3"
                  fill="url(#hc-stripes)"
                />
              )}
              {/* Right label: count + pct */}
              <text
                x={PAD_LEFT + CHART_W + 4}
                y={yAdj + bandH / 2}
                dominantBaseline="central"
                className="text-[9px]"
                fill={cluster.highConcentration ? '#F43F5E' : '#8B8D9E'}
              >
                {cluster.count} pos ({(cluster.notionalPct * 100).toFixed(0)}%)
              </text>
            </g>
          );
        })}

        {/* Mark price line */}
        {markPx !== undefined && (
          <g>
            <line
              x1={PAD_LEFT}
              y1={priceToY(markPx)}
              x2={PAD_LEFT + CHART_W}
              y2={priceToY(markPx)}
              stroke="#22C55E"
              strokeWidth="1"
              strokeDasharray="4 3"
            />
            <text
              x={PAD_LEFT - 4}
              y={priceToY(markPx)}
              textAnchor="end"
              dominantBaseline="central"
              fill="#22C55E"
              className="text-[8px] font-medium"
            >
              Mark
            </text>
          </g>
        )}

        {/* User's liquidation price line */}
        {userLiqPx !== undefined && (
          <g>
            <line
              x1={PAD_LEFT}
              y1={priceToY(userLiqPx)}
              x2={PAD_LEFT + CHART_W}
              y2={priceToY(userLiqPx)}
              stroke="#F43F5E"
              strokeWidth="1"
              strokeDasharray="2 2"
            />
            <text
              x={PAD_LEFT - 4}
              y={priceToY(userLiqPx)}
              textAnchor="end"
              dominantBaseline="central"
              fill="#F43F5E"
              className="text-[8px] font-medium"
            >
              My Liq
            </text>
          </g>
        )}

        {/* Price axis labels (left side) */}
        {clusters.map((cluster, i) => (
          <text
            key={i}
            x={PAD_LEFT - 4}
            y={priceToY(cluster.anchorPx)}
            textAnchor="end"
            dominantBaseline="central"
            fill="#8B8D9E"
            className="text-[8px]"
          >
            {fmtPriceShort(cluster.anchorPx)}
          </text>
        ))}
      </svg>
    </div>
  );
}
