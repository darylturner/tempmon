use std::collections::HashMap;
use time;

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

pub fn generate_temperature_page(temps: &HashMap<String, Option<f32>>) -> String {
    let mut rows = String::new();
    let mut temp_vec: Vec<_> = temps.iter().collect();
    temp_vec.sort_by_key(|(name, _)| name.as_str());

    for (name, _) in temp_vec {
        let escaped = html_escape(name);
        rows.push_str(&format!(
            "<tr><td>{}</td><td id='temp-{}' style='text-align: right;'>--</td></tr>",
            escaped, escaped
        ));
    }

    // truncate the timestamp
    let datetime = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap();

    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
    <meta name="theme-color" content="#eceff4" media="(prefers-color-scheme: light)">
    <meta name="theme-color" content="#3b4252" media="(prefers-color-scheme: dark)">

    <!-- Apple Mobile Web App -->
    <meta name="apple-mobile-web-app-capable" content="yes">
    <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
    <meta name="apple-mobile-web-app-title" content="TempMon">
    <link rel="apple-touch-icon" href="/apple-touch-icon.png">
    <link rel="icon" type="image/png" href="/favicon.png">

    <title>Temperature Monitor</title>
    <style>
        :root {{
            --bg-page: #eceff4;
            --bg-container: #ffffff;
            --bg-header: #e5e9f0;
            --text-primary: #2e3440;
            --text-secondary: #3b4252;
            --border-color: #d8dee9;
            --accent: #5e81ac;
            --accent-hover: #81a1c1;
            --shadow: rgba(0,0,0,0.1);
        }}
        @media (prefers-color-scheme: dark) {{
            :root {{
                --bg-page: #3b4252;
                --bg-container: #2e3440;
                --bg-header: #434c5e;
                --text-primary: #eceff4;
                --text-secondary: #d8dee9;
                --border-color: #4c566a;
                --accent: #88c0d0;
                --accent-hover: #81a1c1;
                --shadow: rgba(0,0,0,0.3);
            }}
        }}
        body {{
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, sans-serif;
            max-width: 800px;
            margin: 40px auto;
            padding: 20px;
            background: var(--bg-page);
            color: var(--text-primary);
        }}
        .container {{
            background: var(--bg-container);
            border-radius: 8px;
            box-shadow: 0 2px 8px var(--shadow);
            padding: 30px;
        }}
        h1 {{
            color: var(--text-primary);
            margin-top: 0;
            border-bottom: 3px solid var(--accent);
            padding-bottom: 10px;
        }}
        table {{
            width: 100%;
            border-collapse: collapse;
            margin-top: 20px;
        }}
        th {{
            text-align: left;
            padding: 15px;
            background: var(--bg-header);
            color: var(--text-primary);
            font-weight: 600;
        }}
        td {{
            padding: 15px;
            border-bottom: 1px solid var(--border-color);
            color: var(--text-secondary);
        }}
        .footer {{
            margin-top: 30px;
            padding-top: 20px;
            border-top: 1px solid var(--border-color);
            color: var(--text-secondary);
            font-size: 0.9em;
        }}
        .footer a {{
            color: var(--accent);
            text-decoration: none;
        }}
        .footer a:hover {{
            color: var(--accent-hover);
            text-decoration: underline;
        }}
        .chart-container {{
            margin-top: 30px;
            padding-top: 20px;
            border-top: 1px solid var(--border-color);
        }}
        .chart-container h2 {{
            color: var(--text-primary);
            margin-bottom: 15px;
            font-size: 1.2em;
        }}
    </style>
    <script src="https://cdn.jsdelivr.net/npm/chart.js"></script>
    <script src="https://cdn.jsdelivr.net/npm/chartjs-adapter-date-fns"></script>
</head>
<body>
    <div class="container">
        <h1>Temperature Monitor</h1>
        <table>
            <thead>
                <tr>
                    <th>Probe</th>
                    <th style="text-align: right;">Temperature</th>
                </tr>
            </thead>
            <tbody>
                {}
            </tbody>
        </table>
        <div class="chart-container">
            <h2>Temperature History</h2>
            <canvas id="historyChart"></canvas>
        </div>
        <div class="footer">
            Last updated: <span id="last-updated">{}</span> UTC<br>
            <a href="/metrics">Prometheus Metrics</a> | <a href="/health">Health Check</a>
        </div>
    </div>
    <script>
        const colors = ['#88c0d0', '#a3be8c', '#ebcb8b', '#bf616a', '#b48ead', '#81a1c1'];
        let chart = null;

        function getCssVar(name) {{
            return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
        }}

        function tempColor(t) {{
            if (t < 22) return '#88c0d0';
            if (t < 38) return '#a3be8c';
            if (t < 42) return '#ebcb8b';
            return '#bf616a';
        }}

        function formatTemp(t) {{
            if (t === null) return "<span style='color: #d08770; font-style: italic;'>Error</span>";
            const color = tempColor(t);
            return `<span style='color: ${{color}}; font-size: 2em; font-weight: bold;'>${{t.toFixed(2)}}°C</span>`;
        }}

        function updateCurrentTemps() {{
            fetch('/api/current')
                .then(r => r.ok ? r.json() : Promise.reject('API error'))
                .then(data => {{
                    for (const [name, temp] of Object.entries(data)) {{
                        const cell = document.getElementById('temp-' + name);
                        if (cell) cell.innerHTML = formatTemp(temp);
                    }}
                    document.getElementById('last-updated').textContent = new Date().toISOString().slice(0, 19).replace('T', ' ');
                }})
                .catch(e => console.error('Failed to fetch current temps:', e));
        }}

        function toChartData(points) {{
            return points.map(p => ({{ x: p.t, y: p.v }}));
        }}

        function updateHistory() {{
            fetch('/api/history?mins=1440&size=10')
                .then(r => r.ok ? r.json() : Promise.reject('API error'))
                .then(data => {{
                    const probes = Object.keys(data).sort();
                    probes.forEach((name, i) => {{
                        if (chart.data.datasets[i]) {{
                            chart.data.datasets[i].data = toChartData(data[name]);
                        }}
                    }});
                    chart.update('none');
                }})
                .catch(e => console.error('Failed to fetch history:', e));
        }}

        // initial chart setup
        fetch('/api/history?mins=1440&size=10')
            .then(r => r.ok ? r.json() : Promise.reject('API error'))
            .then(data => {{
                const probes = Object.keys(data).sort();

                const datasets = probes.map((name, i) => ({{
                    label: name,
                    data: toChartData(data[name]),
                    borderColor: colors[i % colors.length],
                    backgroundColor: colors[i % colors.length] + '20',
                    tension: 0.3,
                    fill: false,
                    spanGaps: true
                }}));

                const textColor = getCssVar('--text-primary');
                const gridColor = getCssVar('--border-color');

                chart = new Chart(document.getElementById('historyChart'), {{
                    type: 'line',
                    data: {{ datasets }},
                    options: {{
                        responsive: true,
                        animation: false,
                        interaction: {{ intersect: false, mode: 'index' }},
                        plugins: {{
                            legend: {{ labels: {{ color: textColor }} }}
                        }},
                        scales: {{
                            x: {{
                                type: 'time',
                                time: {{
                                    unit: 'hour',
                                    displayFormats: {{ hour: 'HH:mm' }},
                                    tooltipFormat: 'HH:mm'
                                }},
                                ticks: {{ color: textColor, maxRotation: 0 }},
                                grid: {{ color: gridColor }}
                            }},
                            y: {{
                                ticks: {{ color: textColor, callback: v => v + '°C' }},
                                grid: {{ color: gridColor }}
                            }}
                        }}
                    }}
                }});

                // initial load
                updateCurrentTemps();

                // poll every 15 seconds
                setInterval(updateCurrentTemps, 15000);
                setInterval(updateHistory, 60000);

                // update chart colors on theme change
                window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {{
                    const textColor = getCssVar('--text-primary');
                    const gridColor = getCssVar('--border-color');
                    chart.options.plugins.legend.labels.color = textColor;
                    chart.options.scales.x.ticks.color = textColor;
                    chart.options.scales.x.grid.color = gridColor;
                    chart.options.scales.y.ticks.color = textColor;
                    chart.options.scales.y.grid.color = gridColor;
                    chart.update('none');
                }});
            }})
            .catch(e => console.error('Failed to initialize chart:', e));
    </script>
</body>
</html>"##,
        rows, datetime
    )
}
