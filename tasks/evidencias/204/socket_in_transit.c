// Does a socket in flight survive when its sender closes its copy?
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
#include <fcntl.h>
static volatile int stop;
static int give(int ch,int fd){char b=1;struct iovec v={&b,1};char c[CMSG_SPACE(4)]={0};struct msghdr m={.msg_iov=&v,.msg_iovlen=1,.msg_control=c,.msg_controllen=sizeof c};struct cmsghdr*h=CMSG_FIRSTHDR(&m);h->cmsg_level=SOL_SOCKET;h->cmsg_type=SCM_RIGHTS;h->cmsg_len=CMSG_LEN(4);memcpy(CMSG_DATA(h),&fd,4);return sendmsg(ch,&m,0)==1?0:-1;}
static int take(int ch){char b;struct iovec v={&b,1};char c[CMSG_SPACE(4)]={0};struct msghdr m={.msg_iov=&v,.msg_iovlen=1,.msg_control=c,.msg_controllen=sizeof c};if(recvmsg(ch,&m,0)!=1)return -1;int fd;memcpy(&fd,CMSG_DATA(CMSG_FIRSTHDR(&m)),4);return fd;}
static void*churn(void*a){while(!stop){int p[2];if(!socketpair(AF_UNIX,SOCK_STREAM,0,p)){close(p[0]);close(p[1]);}}return 0;}
int main(int n,char**a){int hold=atoi(a[1]),churners=atoi(a[2]),rounds=atoi(a[3]);pthread_t t[8];for(int i=0;i<churners;i++)pthread_create(t+i,0,churn,0);
 int ch[2];socketpair(AF_UNIX,SOCK_STREAM,0,ch);int dead=0,other=0;
 for(int i=0;i<rounds;i++){int p[2];socketpair(AF_UNIX,SOCK_STREAM,0,p);give(ch[0],p[0]);if(!hold)close(p[0]);int g=take(ch[1]);if(hold)close(p[0]);
  fcntl(g,F_SETFL,O_NONBLOCK);char b;ssize_t r=recv(g,&b,1,0);if(r==0)dead++;else if(!(r<0&&errno==EAGAIN))other++;close(g);close(p[1]);}
 stop=1;for(int i=0;i<churners;i++)pthread_join(t[i],0);printf("hold=%d churners=%d rounds=%d cut=%d other=%d\n",hold,churners,rounds,dead,other);}
