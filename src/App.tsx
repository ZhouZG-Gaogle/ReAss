import { App as AntdApp, ConfigProvider } from 'antd';
import zhCN from 'antd/locale/zh_CN';
import Workspace from './Workspace';

export default function App() {
  return (
    <ConfigProvider
      locale={zhCN}
      theme={{
        token: {
          colorPrimary: '#1677ff',
          borderRadius: 8,
          fontFamily: '"PingFang SC","Microsoft YaHei","Noto Sans SC","Segoe UI",sans-serif',
        },
      }}
    >
      <AntdApp>
        <Workspace />
      </AntdApp>
    </ConfigProvider>
  );
}
