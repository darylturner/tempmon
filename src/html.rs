use std::collections::HashMap;
use time;

pub fn generate_temperature_page(temps: &HashMap<String, Option<f32>>) -> String {
    let mut rows = String::new();
    let mut temp_vec: Vec<_> = temps.iter().collect();
    temp_vec.sort_by_key(|(name, _)| name.as_str());

    for (name, _) in temp_vec {
        rows.push_str(&format!(
            "<tr><td style='padding: 15px; border-bottom: 1px solid #4c566a;'>{}</td>\
             <td id='temp-{}' style='padding: 15px; border-bottom: 1px solid #4c566a; text-align: right;'>--</td></tr>",
            name, name
        ));
    }

    // truncate the timestamp
    let datetime = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap();

    format!(
        r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">

    <!-- Apple Mobile Web App -->
    <meta name="apple-mobile-web-app-capable" content="yes">
    <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
    <meta name="apple-mobile-web-app-title" content="TempMon">

    <title>Temperature Monitor</title>
    <style>
        body {{
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, sans-serif;
            max-width: 800px;
            margin: 40px auto;
            padding: 20px;
            background: #3b4252;
            color: #eceff4;
        }}
        .container {{
            background: #2e3440;
            border-radius: 8px;
            box-shadow: 0 2px 8px rgba(0,0,0,0.3);
            padding: 30px;
        }}
        h1 {{
            color: #eceff4;
            margin-top: 0;
            border-bottom: 3px solid #88c0d0;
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
            background: #434c5e;
            color: #eceff4;
            font-weight: 600;
        }}
        td {{
            color: #d8dee9;
        }}
        .footer {{
            margin-top: 30px;
            padding-top: 20px;
            border-top: 1px solid #4c566a;
            color: #d8dee9;
            font-size: 0.9em;
        }}
        .footer a {{
            color: #88c0d0;
            text-decoration: none;
        }}
        .footer a:hover {{
            color: #81a1c1;
            text-decoration: underline;
        }}
        .chart-container {{
            margin-top: 30px;
            padding-top: 20px;
            border-top: 1px solid #4c566a;
        }}
        .chart-container h2 {{
            color: #eceff4;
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
            <h2>Temperature History (Last 24 Hours)</h2>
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
                .then(r => r.json())
                .then(data => {{
                    for (const [name, temp] of Object.entries(data)) {{
                        const cell = document.getElementById('temp-' + name);
                        if (cell) cell.innerHTML = formatTemp(temp);
                    }}
                    document.getElementById('last-updated').textContent = new Date().toISOString().slice(0, 19).replace('T', ' ');
                }});
        }}

        function toChartData(points) {{
            return points.map(p => ({{ x: p.t, y: p.v }}));
        }}

        function updateHistory() {{
            fetch('/api/history?mins=1440')
                .then(r => r.json())
                .then(data => {{
                    const probes = Object.keys(data).sort();
                    probes.forEach((name, i) => {{
                        if (chart.data.datasets[i]) {{
                            chart.data.datasets[i].data = toChartData(data[name]);
                        }}
                    }});
                    chart.update('none');
                }});
        }}

        // initial chart setup
        fetch('/api/history?mins=1440')
            .then(r => r.json())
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

                chart = new Chart(document.getElementById('historyChart'), {{
                    type: 'line',
                    data: {{ datasets }},
                    options: {{
                        responsive: true,
                        animation: false,
                        interaction: {{ intersect: false, mode: 'index' }},
                        plugins: {{
                            legend: {{ labels: {{ color: '#eceff4' }} }}
                        }},
                        scales: {{
                            x: {{
                                type: 'time',
                                time: {{
                                    unit: 'hour',
                                    displayFormats: {{ hour: 'HH:mm' }},
                                    tooltipFormat: 'HH:mm'
                                }},
                                ticks: {{ color: '#d8dee9', maxRotation: 0 }},
                                grid: {{ color: '#4c566a' }}
                            }},
                            y: {{
                                ticks: {{ color: '#d8dee9', callback: v => v + '°C' }},
                                grid: {{ color: '#4c566a' }}
                            }}
                        }}
                    }}
                }});

                // initial load
                updateCurrentTemps();

                // poll every 15 seconds
                setInterval(updateCurrentTemps, 15000);
                setInterval(updateHistory, 60000);
            }});
    </script>
</body>
</html>"#,
        rows, datetime
    )
}
