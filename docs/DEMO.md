# Position Health — Demo

## POST /api/position/health

```bash
curl -X POST http://localhost:3000/api/position/health \
  -H "Content-Type: application/json" \
  -d '{
    "entry_price": "65000",
    "size": "0.1",
    "leverage": "10",
    "mark_price": "65200",
    "stop_price": "60000"
  }'
```

### Example Response

```json
{
  "unrealized_pnl": "20",
  "pnl_percent": "0.003076923076923076923076923076923076923",
  "liquidation_price": "59100",
  "liquidation_distance_abs": "6100",
  "liquidation_distance_pct": "0.09355828220858895705521472392638036809",
  "risk_to_capital": "0.07975460122699386503067484662576687116"
}
```

## POST /api/position/health — Live Snapshot (no mark_price)

If `mark_price` is omitted, the endpoint uses the current live market mark from the WebSocket stream.

```bash
curl -X POST http://localhost:3000/api/position/health \
  -H "Content-Type: application/json" \
  -d '{
    "entry_price": "65000",
    "size": "0.1",
    "leverage": 10
  }'
```

Returns 503 if the WebSocket stream has not yet published a snapshot.

### Notes

- `mark_price` is optional. Omit it to use the live BTC mark price from the WebSocket stream.
- `stop_price` is optional. When omitted, `risk_to_capital` is `null`.
- All decimal values are transmitted as strings (no floating-point).
