const ws = new WebSocket('ws://127.0.0.1:9020');
const msgs = JSON.parse(process.argv[2]);
ws.onopen = () => { for (const m of msgs) ws.send(JSON.stringify(m)); setTimeout(() => process.exit(0), 300); };
