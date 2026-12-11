import { Hono } from 'hono';
import { HTTPException } from 'hono/http-exception';

const app = new Hono();
app.get('/health', (c) => {
  if (!c) throw new HTTPException(400);
  return c.text('ok');
});
export default app;
